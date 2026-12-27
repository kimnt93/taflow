"""One number for each bar, and totals from the first bar on.

The inverse and circular functions are worked out with 60 decimal digits from
the formulas of the NIST Digital Library of Mathematical Functions, so nothing
of NumPy, of `math` or of the C library is on this side.
"""

from __future__ import annotations

import math
from collections.abc import Callable
from decimal import Decimal, localcontext
from fractions import Fraction

NAN = math.nan
DIGITS = 60
PI = Decimal(
    "3.14159265358979323846264338327950288419716939937510582097494459230781640"
)


def _pointwise(
    formula: Callable[[Decimal], Decimal | float],
) -> Callable[..., list[float]]:
    def every_bar(values: list[float]) -> list[float]:
        with localcontext() as context:
            context.prec = DIGITS
            return [
                NAN if math.isnan(value) else float(formula(Decimal(value)))
                for value in values
            ]

    return every_bar


def _absolute(x: Decimal) -> Decimal:
    return x if x >= 0 else -x


def _inverse_cosh(x: Decimal) -> Decimal | float:
    """DLMF 4.37.19, on the real numbers from 1."""
    return (x + ((x - 1) * (x + 1)).sqrt()).ln() if x >= 1 else NAN


def _inverse_sinh(x: Decimal) -> Decimal:
    """DLMF 4.37.16. The function is odd, which keeps a negative sum exact."""
    size = (abs(x) + (x * x + 1).sqrt()).ln()
    return size if x >= 0 else -size


def _inverse_tanh(x: Decimal) -> Decimal | float:
    """DLMF 4.37.24, between -1 and 1."""
    if abs(x) == 1:
        return math.copysign(math.inf, x)
    return ((1 + x) / (1 - x)).ln() / 2 if abs(x) < 1 else NAN


def _cube_root(x: Decimal) -> Decimal:
    """Find the real number whose cube is x."""
    if x == 0:
        return x
    size = (abs(x).ln() / 3).exp()
    return size if x > 0 else -size


def _cotangent(x: Decimal) -> Decimal | float:
    """DLMF 4.14.7, cos x / sin x, from the power series of both."""
    if x == 0:
        return math.copysign(math.inf, x)
    angle = x % (2 * PI)
    sine = cosine = Decimal(0)
    term = Decimal(1)
    for power in range(120):
        signed = term if power % 4 < 2 else -term
        if power % 2:
            sine += signed
        else:
            cosine += signed
        term = term * angle / (power + 1)
    return cosine / sine


def _natural_log_of_one_more(x: Decimal) -> Decimal | float:
    if x == -1:
        return -math.inf
    return (1 + x).ln() if x > -1 else NAN


absolute = _pointwise(_absolute)
inverse_cosh = _pointwise(_inverse_cosh)
inverse_sinh = _pointwise(_inverse_sinh)
inverse_tanh = _pointwise(_inverse_tanh)
cube_root = _pointwise(_cube_root)
cotangent = _pointwise(_cotangent)
degrees = _pointwise(lambda x: x * 180 / PI)
radians = _pointwise(lambda x: x * PI / 180)
natural_log_of_one_more = _pointwise(_natural_log_of_one_more)


def signed_power(values: list[float], exponent: float = 2.0) -> list[float]:
    """Raise the size of a number to a power and give it back its sign."""

    def one(x: float) -> float:
        if math.isnan(x):
            return NAN
        size = math.pow(abs(x), exponent)
        return -size if x < 0 else size if x > 0 else 0.0

    return [one(x) for x in values]


def _totals(
    total: Callable[[list[float]], float],
) -> Callable[..., list[float]]:
    """Work out every bar again from all bars up to it."""

    def every_bar(values: list[float]) -> list[float]:
        prefixes = (values[: bar + 1] for bar in range(len(values)))
        return [
            NAN if any(map(math.isnan, prefix)) else total(prefix)
            for prefix in prefixes
        ]

    return every_bar


def _product(prefix: list[float]) -> float:
    exact = math.prod(map(Fraction, prefix))
    try:
        return float(exact)
    except OverflowError:
        return math.inf if exact > 0 else -math.inf


cumulative_sum = _totals(math.fsum)
cumulative_product = _totals(_product)
cumulative_maximum = _totals(max)
cumulative_minimum = _totals(min)


def cumulative_count(values: list[float]) -> list[float]:
    return [float(len(values[: bar + 1])) for bar in range(len(values))]


def _drawdown(prefix: list[float]) -> float:
    peak = max(prefix)
    return (prefix[-1] - peak) / peak if peak != 0 else 0.0


drawdown = _totals(_drawdown)
