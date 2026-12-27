"""One metric class on one series by every way to feed it (rule R1).

A metric gives one number for the whole series. So the reference for bar `n`
is a new state that gets the first `n` observations at once.
"""

from __future__ import annotations

import inspect
import struct
from collections.abc import Callable
from typing import Any

import numpy as np
import seeds
import taflow.metrics
from bit_comparison import INTEGER, NONE, REFUSED, Part, to_codes
from indicator_paths import Parameters, split
from seeds import generator

CHECKS = ("chunks", "empty", "append", "value", "replay", "equity")
OBSERVATIONS = 60
# from_equity and from_returns round the same numbers in another order.
EQUITY_TOLERANCE = (1e-9, 1e-12)
EPSILON = np.finfo(np.float64).eps
CAPITAL = 10_000.0
REQUIRED = {"number_of_trials": 5, "annual_sharpe_ratio_variance": 0.5}
OTHER = {
    "periods_per_year": 12.0,
    "annual_risk_free_rate": 0.03,
    "annual_required_return": 0.05,
    "annual_benchmark_sharpe_ratio": 0.5,
    "confidence": 0.8,
    "confidence_level": 0.8,
    "cutoff": 0.2,
    "annualized": False,
    "number_of_trials": 20,
    "annual_sharpe_ratio_variance": 0.1,
}
PIPELINE = "MetricPipeline"
# This one takes a whole matrix at once, so there is nothing to split.
WHOLE_ONLY = "from_weights_and_covariance"
# The third return brings the equity back to its peak. Rounded twice, as from
# the equity, it stays below by the last bit.
RECOVERY = (0.15, -0.2, 0.25, -0.05, 0.25, 0.15, -0.15)
# The same without the last fall. That one lasts to the end of the series, longer
# than the two falls before it do as one, so a duration did not show the fault.
REGAINED = RECOVERY[:-1]
Inputs = tuple[np.ndarray, ...]


def make_returns() -> dict[str, np.ndarray]:
    """Return the simple returns of the main asset by the name of the data."""
    rng = generator("metrics")
    returns = -0.02 + 0.041 * rng.random(OBSERVATIONS)
    ruin = returns.copy()
    ruin[OBSERVATIONS // 2] = -1.0
    jump = returns.copy()
    jump[OBSERVATIONS // 3] = 1e6
    recovery = np.zeros(OBSERVATIONS)
    recovery[: len(RECOVERY)] = RECOVERY
    regained = np.zeros(OBSERVATIONS)
    regained[: len(REGAINED)] = REGAINED
    return {
        "random": returns,
        "recovery": recovery,
        "regained": regained,
        "ties": np.round(returns, 2),
        "flat": np.zeros(OBSERVATIONS),
        "gains": np.full(OBSERVATIONS, 0.01),
        "losses": np.full(OBSERVATIONS, -0.01),
        "ruin": ruin,
        "spike": jump,
    }


def _to_domain(method: str, returns: np.ndarray) -> np.ndarray:
    if method == "from_equity":
        return 100.0 * np.cumprod(np.append(1.0, 1.0 + returns))
    if method in ("from_pnl", "from_trades"):
        return returns * 1_000.0
    if method in ("from_positions", "from_weights"):
        return np.round(returns * 100.0) / 4.0
    if method == "from_risk_contributions":
        return np.abs(returns)
    return returns.copy()


def make_series(method: str, paired: bool) -> dict[str, Inputs]:
    """Return the input of one `from_*` method by the name of the data."""
    benchmark = 0.03 * generator("benchmark").random(OBSERVATIONS) - 0.015
    series = {}
    for name, returns in make_returns().items():
        inputs = [_to_domain(method, returns)]
        if paired:
            inputs.append(_to_domain(method, 0.5 * returns + benchmark))
        series[name] = tuple(inputs)
    if paired:
        # In whole 64ths, so that the excess has no rounding of its own.
        steps = np.round(4.0 * generator("steps").random(OBSERVATIONS)) / 64.0
        still = np.full(OBSERVATIONS, 0.01)
        pairs = {
            "still-benchmark": (make_returns()["random"], still),
            "still-excess": (steps + 1.0 / 64.0, steps),
        }
        for name, pair in pairs.items():
            series[name] = tuple(_to_domain(method, side) for side in pair)
    third = OBSERVATIONS // 3
    for name, value, places in (
        ("nan", np.nan, (third, third + 2)),
        ("nan-start", np.nan, (0,)),
        ("infinity", np.inf, (third,)),
    ):
        inputs = tuple(array.copy() for array in series["random"])
        for array in inputs:
            array[list(places)] = value
        if name == "nan":
            # A pair of which only one side is missing.
            inputs[0][2 * third] = value
        series[name] = inputs
    return series


def is_paired(cls: type, method: str) -> bool:
    names = [*inspect.signature(getattr(cls, method)).parameters]
    return any(name.startswith("benchmark") for name in names)


def methods(cls: type) -> list[str]:
    """Return the names of the inputs that a class takes bar by bar."""
    found = [name for name in dir(cls) if name.startswith("from_")]
    return [name for name in found if name != WHOLE_ONLY]


def make_parameters(cls: type) -> dict[str, Parameters]:
    names = [*inspect.signature(cls.__init__).parameters]
    required = {key: REQUIRED[key] for key in names if key in REQUIRED}
    chosen = {"default": required}
    others = {key: OTHER[key] for key in names if key in OTHER}
    if others:
        chosen["other"] = others
    if "peak_tolerance" in names:
        for name in ("default", "other"):
            if name in chosen:
                tolerance = {"peak_tolerance": "rounding"}
                chosen[f"rounding-{name}"] = chosen[name] | tolerance
    if "nan_policy" in names:
        chosen["raise-on-nan"] = required | {"nan_policy": "raise"}
    return chosen


def make_pipeline(method: str) -> Any:
    """Return a pipeline of every metric that takes the input."""
    pipeline = getattr(taflow.metrics, PIPELINE)()
    capital = "initial_capital"
    wanted = capital in inspect.signature(getattr(pipeline, method)).parameters
    for name in taflow.metrics.__all__:
        cls = getattr(taflow.metrics, name)
        if name == PIPELINE or not hasattr(cls, method):
            continue
        parameters = inspect.signature(getattr(cls, method)).parameters
        if is_paired(cls, method) or wanted != (capital in parameters):
            continue
        pipeline.add(name, cls(**make_parameters(cls)["default"]))
    return pipeline


def start(state: Any, method: str, inputs: Inputs) -> Any:
    """Choose the kind of input and feed the first observations."""
    function = getattr(state, method)
    names = inspect.signature(function).parameters
    capital = [CAPITAL for name in names if name.endswith("initial_capital")]
    return function(*inputs, *capital)


def _bits(value: Any) -> Any:
    if isinstance(value, dict):
        return {key: _bits(item) for key, item in value.items()}
    if isinstance(value, float):
        return "nan" if value != value else struct.pack("<d", value)
    return (type(value).__name__, value)


def _to_codes(values: list[Any]) -> np.ndarray:
    codes = []
    for value in values:
        if value is None:
            codes.append((NONE, 0))
        elif value is ValueError:
            codes.append((REFUSED, 0))
        elif isinstance(value, float):
            codes.extend(to_codes(np.array([value]), ()).tolist())
        elif isinstance(value, dict):
            # A pipeline that takes what the other side refuses.
            codes.append((INTEGER, len(value)))
        else:
            codes.append((INTEGER, int(value)))
    return np.array(codes, dtype=np.int64)


def _by_name(left: Any, right: Any) -> list[tuple[str, Any, Any]]:
    """Return the pairs of values; a pipeline has one for each metric."""
    if isinstance(left, dict) and isinstance(right, dict):
        names = sorted(left.keys() | right.keys())
        return [(name, left.get(name), right.get(name)) for name in names]
    return [("", left, right)]


def _differs(
    found: list[Any], expected: list[Any], bars: list[int]
) -> list[Part]:
    """Return a part for each metric that differs, with all its bars."""
    differing: dict[str, list[tuple[int, Any, Any]]] = {}
    for bar, *pair in zip(bars, found, expected):
        for name, left, right in _by_name(*pair):
            if _bits(left) != _bits(right):
                differing.setdefault(name, []).append((bar, left, right))
    parts = []
    for name, rows in differing.items():
        places, left, right = zip(*rows)
        parts.append(
            Part(
                name,
                f"after {places[0]} observations: "
                f"{left[0]!r} and {right[0]!r}",
                np.array(places, dtype=np.int64).reshape(-1, 1),
                _to_codes(left),
                _to_codes(right),
            )
        )
    if len(found) != len(expected):
        parts.append(Part("", f"{len(found)} and {len(expected)} steps"))
    return parts


def _refused(feed: Callable[[], Any]) -> bool:
    """Tell whether the input is refused; any other error is a crash."""
    try:
        feed()
    except ValueError:
        return True
    return False


def _feed(state: Any, inputs: Inputs, parts: list[slice]) -> list[Any]:
    """Return the value after each part, up to the first refused one."""
    values = []
    for part in parts:
        if _refused(lambda: state.extend(*[a[part] for a in inputs])):
            return [*values, ValueError]
        values.append(state.value)
    return values


def _reference(
    make: Callable[[], Any], method: str, inputs: Inputs
) -> list[Any]:
    """Return the value of every first part of the series, taken at once."""
    values = []
    for bar in range(1, len(inputs[0]) + 1):
        state = make()
        if _refused(lambda: start(state, method, [a[:bar] for a in inputs])):
            return [*values, ValueError]
        values.append(state.compute())
    return values


def run(
    make: Callable[[], Any], method: str, inputs: Inputs
) -> dict[str, list[Part]]:
    """Return for every check all that differs.

    An observation that is refused, such as an infinite return, must be
    refused on every way; the comparison ends there.
    """
    found: dict[str, list[Part]] = {check: [] for check in CHECKS}
    nothing = tuple(array[:0] for array in inputs)
    rows = _reference(make, method, inputs)
    bars = len(rows)
    refused = rows[-1] is ValueError
    parts = list(split(len(inputs[0]), generator(f"split {method}")))
    ends = [min(part.stop, bars) for part in parts]
    ends = ends[: 1 + sum(end < bars for end in ends)]

    chunked = start(make(), method, nothing)
    values = _feed(chunked, inputs, parts)
    found["chunks"] = _differs(values, [rows[end - 1] for end in ends], ends)

    ticked = start(make(), method, nothing)
    values = []
    for bar in zip(*(array.tolist() for array in inputs)):
        if _refused(lambda: ticked.append(*bar)):
            values.append(ValueError)
            break
        values.append(ticked.value)
    found["value"] = _differs(values, rows, [*range(1, bars + 1)])
    if refused:
        return found

    whole = start(make(), method, inputs)
    last = [whole.compute(), len(whole)]
    found["append"] = _differs(
        [ticked.compute(), len(ticked)], last, [bars] * 2
    )
    whole.extend(*nothing)
    found["empty"] = _differs([whole.compute(), len(whole)], last, [bars] * 2)
    whole.reset()
    cleared = start(make(), method, nothing)
    expected = [cleared.compute(), len(cleared), *last]
    values = [whole.compute(), len(whole)]
    whole.extend(*inputs)
    values += [whole.compute(), len(whole)]
    found["replay"] = _differs(values, expected, [0, 0, bars, bars])
    return found


def rounding(
    name: str, parameters: Parameters, returns: Inputs, value: float
) -> float:
    """Return how far rounding alone may move a metric with another seed.

    It is zero with the fixed seed and for every class but `Alpha`. That one is
    the small difference `mean - beta * benchmark_mean`, for each year: with one
    huge return both sides are large. A mean of n numbers has rounded n times,
    each time by at most `EPSILON` of the mean size of the numbers. The power
    that makes a year of a period then multiplies the error by its slope.
    """
    if name != "Alpha" or seeds.ACTIVE == seeds.SEED:
        return 0.0
    asset, benchmark = returns
    beta = np.cov(asset, benchmark, ddof=0)[0, 1] / np.var(benchmark)
    size = np.abs(asset).mean() + abs(beta) * np.abs(benchmark).mean()
    periods = parameters.get("periods_per_year", 252.0)
    slope = periods * (1.0 + value) ** (1.0 - 1.0 / periods)
    return EPSILON * len(asset) * size * slope


def compare_equity(
    make: Callable[[], Any],
    equity: Inputs,
    returns: Inputs,
    bound: Callable[[float], float],
) -> list[Part]:
    """Return how the metric of an equity differs from that of its returns.

    `bound` gives what a value of the returns may differ by beside the tolerance.
    """
    left = start(make(), "from_equity", equity).compute()
    right = start(make(), "from_returns", returns).compute()
    if not isinstance(left, dict):
        left, right = {"value": left}, {"value": right}
    parts = []
    for name, value in left.items():
        other = right[name]
        if value is None or other is None:
            same = value is other
        else:
            relative, absolute = EQUITY_TOLERANCE
            absolute += bound(other)
            same = bool(np.isclose(value, other, relative, absolute))
        if not same:
            text = f"{value!r} from equity, {other!r} from returns"
            bars = np.array([[len(returns[0])]])
            pair = _to_codes([value]), _to_codes([other])
            parts.append(Part(name, text, bars, *pair))
    return parts
