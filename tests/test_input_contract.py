"""What every indicator class does with input that it cannot use.

- R3: series of different length are refused before any state changes.
- R4: a constructor returns or refuses. A size has a limit of 2**24, NaN is
  refused, and an infinity is accepted only where it gives a defined result.

The classes and their parameters come from the package and the signatures, so a
new class is tested without a change here. A new parameter that takes an infinity
fails until it is in `ACCEPTED_INFINITIES`.
"""

from __future__ import annotations

import inspect
import math
import subprocess
import sys

import numpy as np
import pytest

import taflow.indicators
from tests.differential.market_series import input_names, make_market

LARGEST = 2**24
INFINITY = math.inf

# The infinities that a parameter takes: their outputs are of the same kind
# (finite, infinite, flag) as with 1e300, and not all NaN.
ACCEPTED_INFINITIES = {
    "CumulativeSumControlChart": {"threshold": (INFINITY,)},
    "FracDiff": {"threshold": (INFINITY,)},
    "InverseFisherTransform": {"scale": (INFINITY, -INFINITY)},
    "JurikMovingAverage": {"phase": (INFINITY, -INFINITY)},
    "KalmanHedgeRatio": {"observation_variance": (INFINITY,)},
    "OrderBlock": {"threshold": (INFINITY,)},
    "ParabolicSar": {"acceleration": (INFINITY,), "maximum": (INFINITY,)},
    "ParabolicSarExtended": {
        "start_value": (INFINITY,),
        "acceleration_init_long": (INFINITY,),
        "acceleration_long": (INFINITY,),
        "acceleration_max_long": (INFINITY,),
        "acceleration_init_short": (INFINITY,),
        "acceleration_short": (INFINITY,),
        "acceleration_max_short": (INFINITY,),
    },
    "RollingOmegaRatio": {"threshold": (INFINITY, -INFINITY)},
    "RollingVariance": {"nbdev": (INFINITY, -INFINITY)},
    "SignedPower": {"exponent": (INFINITY, -INFINITY)},
    "Squeeze": {"bb_std": (INFINITY,), "kc_scalar": (INFINITY,)},
    "SqueezePro": {"bb_std": (INFINITY,), "kc_scalar_wide": (INFINITY,)},
}

CLASSES = [getattr(taflow.indicators, name) for name in taflow.indicators.__all__]
# These numbers choose something, and size nothing.
NOT_A_SIZE = ("average_type", "matype", "utc_offset_minutes")


def parameters(cls: type, kind: type) -> list[str]:
    """Return the names of the parameters of a kind, by their default."""
    found = inspect.signature(cls).parameters.values()
    # The default `None` of one parameter stands for a number.
    names = [p.name for p in found if type(p.default) is kind]
    if kind is float:
        names += [p.name for p in found if p.default is None]
    return names


SIZES = [
    (cls, name)
    for cls in CLASSES
    for name in parameters(cls, int)
    if not name.endswith(NOT_A_SIZE)
]
FLOATS = [(cls, name) for cls in CLASSES for name in parameters(cls, float)]
WITH_SEVERAL_SERIES = [
    cls
    for cls in CLASSES
    if hasattr(cls, "extend") and len(inspect.signature(cls.extend).parameters) > 2
]


def named(value: object) -> str:
    return value.__name__ if isinstance(value, type) else str(value)


@pytest.fixture(scope="module")
def market() -> dict[str, np.ndarray]:
    return make_market(np.random.default_rng(16), 400)


def series_of(cls: type, market: dict[str, np.ndarray]) -> list[np.ndarray]:
    return [market[name] for name in input_names(cls)]


def outputs(state: object) -> tuple[np.ndarray, ...]:
    result = state.compute()
    return result if isinstance(result, tuple) else (result,)


def seen(state: object) -> tuple:
    """Return all that a caller can read, by bits; one NaN is like another."""
    history = [(a.dtype.str, a.shape, a.tobytes()) for a in outputs(state)]
    return len(state), repr(state.value), history


def test_every_parameter_has_a_kind():
    for cls in CLASSES:
        names = set(inspect.signature(cls).parameters)
        known = {*parameters(cls, int), *parameters(cls, float), *parameters(cls, str)}
        assert names == known, cls.__name__


@pytest.mark.parametrize("cls", WITH_SEVERAL_SERIES, ids=named)
def test_series_of_different_length_change_nothing(cls, market):
    series = series_of(cls, market)
    for before in (0, 3, 300):
        state, untouched = cls(), cls()
        for each in (state, untouched):
            each.extend(*(values[:before] for values in series))
        expected = seen(untouched)
        for place in range(len(series)):
            for length in (19, 21, 0):
                call = [values[before : before + 20] for values in series]
                call[place] = series[place][before : before + length]
                with pytest.raises(ValueError):
                    state.extend(*call)
                assert seen(state) == expected, (before, place, length)
        for bar in range(before, before + 5):
            for each in (state, untouched):
                each.append(*(values[bar].item() for values in series))
            assert repr(state.value) == repr(untouched.value)
        for each in (state, untouched):
            each.extend(*(values[before + 5 :] for values in series))
        assert seen(state) == seen(untouched)


@pytest.mark.parametrize(("cls", "name"), SIZES, ids=named)
def test_a_size_above_the_limit_is_refused(cls, name):
    for size in (LARGEST + 1, 2**63, 2**64 - 1):
        with pytest.raises(ValueError):
            cls(**{name: size})


@pytest.mark.parametrize(("cls", "name"), FLOATS, ids=named)
def test_nan_is_refused_and_an_infinity_only_where_it_is_taken(cls, name, market):
    with pytest.raises(ValueError):
        cls(**{name: math.nan})
    accepted = ACCEPTED_INFINITIES.get(cls.__name__, {}).get(name, ())
    for value in (INFINITY, -INFINITY):
        if value not in accepted:
            with pytest.raises(ValueError):
                cls(**{name: value})
            continue
        series = series_of(cls, market)
        got = outputs(cls(**{name: value}).extend(*series))
        near = outputs(cls(**{name: math.copysign(1e300, value)}).extend(*series))
        for left, right in zip(got, near, strict=True):
            np.testing.assert_array_equal(np.isnan(left), np.isnan(right))
            np.testing.assert_array_equal(np.isinf(left), np.isinf(right))
        assert not all(np.isnan(output).all() for output in got)


def test_the_table_of_infinities_names_parameters():
    known = {(cls.__name__, name) for cls, name in FLOATS}
    table = {(cls, name) for cls, names in ACCEPTED_INFINITIES.items() for name in names}
    assert table <= known


SIZES_IN_A_PROCESS = """
import taflow.indicators

refused = 0
for cls, name in {sizes}:
    for size in ({limit} + 1, 2**32, 2**40, 2**62, 2**64 - 1):
        try:
            getattr(taflow.indicators, cls)(**{{name: size}})
        except ValueError:
            refused += 1
print("refused", refused)
"""


def test_a_process_goes_on_after_every_refusal():
    sizes = [(cls.__name__, name) for cls, name in SIZES]
    script = SIZES_IN_A_PROCESS.format(sizes=sizes, limit=LARGEST)
    done = subprocess.run(
        [sys.executable, "-c", script], capture_output=True, text=True, timeout=120
    )
    assert (done.returncode, done.stderr) == (0, "")
    assert done.stdout == f"refused {5 * len(sizes)}\n"
