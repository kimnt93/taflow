"""What every indicator class does with input that it cannot use.

- R3: series of different length are refused before any state changes.
- R4: a constructor returns or refuses. A size has a limit of 2**24 and NaN is
  refused. An infinity is refused where, on moving prices, it gives a NaN that
  1e300 does not give, or only NaN.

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

BOTH = (INFINITY, -INFINITY)

# The infinities that a parameter takes. On moving prices they give no NaN that
# 1e300 does not give, and not only NaN. An infinite output is a result.
ACCEPTED_INFINITIES = {
    "BollingerBands": {"deviations_up": BOTH, "deviations_down": BOTH},
    "CumulativeSumControlChart": {"threshold": (INFINITY,)},
    "FracDiff": {"threshold": (INFINITY,)},
    "InverseFisherTransform": {"scale": BOTH},
    "JurikMovingAverage": {"phase": BOTH},
    "KalmanHedgeRatio": {"observation_variance": (INFINITY,)},
    "KeltnerChannels": {"multiplier": BOTH},
    "OrderBlock": {"threshold": (INFINITY,)},
    "ParabolicMovingAverageStop": {"multiplier": BOTH},
    "ParabolicSar": {"acceleration": BOTH, "maximum": BOTH},
    "ParabolicSarExtended": {
        "start_value": BOTH,
        "offset_on_reverse": BOTH,
        "acceleration_init_long": BOTH,
        "acceleration_long": BOTH,
        "acceleration_max_long": BOTH,
        "acceleration_init_short": BOTH,
        "acceleration_short": BOTH,
        "acceleration_max_short": BOTH,
    },
    "RollingOmegaRatio": {"threshold": BOTH},
    "RollingStandardDeviation": {"nbdev": BOTH},
    "RollingVariance": {"nbdev": BOTH},
    "SignedPower": {"exponent": BOTH},
    "Squeeze": {"bb_std": (INFINITY,), "kc_scalar": (INFINITY,)},
    "SqueezePro": {"bb_std": (INFINITY,), "kc_scalar_wide": (INFINITY,)},
    "Supertrend": {"multiplier": (INFINITY,)},
}

# The infinities that 0.1.2 took and that the rule refuses. With `d`, 0.1.2 did
# not return; the others gave a NaN that 1e300 does not give, or only NaN.
NEWLY_REFUSED_INFINITIES = [
    ("ArnaudLegouxMovingAverage", "sigma", INFINITY),
    ("FracDiff", "d", INFINITY),
    ("SchaffTrendCycle", "factor", INFINITY),
    ("TripleExponentialAverage", "volume_factor", INFINITY),
    ("TripleExponentialAverage", "volume_factor", -INFINITY),
]

CLASSES = [getattr(taflow.indicators, name) for name in taflow.indicators.__all__]
# These numbers choose something, and size nothing.
NOT_A_SIZE = ("average_type", "matype", "utc_offset_minutes")
# The kind of a parameter whose default is no number.
KINDS = {"bin_size": float, "max_zones": int}


def parameters(cls: type, kind: type) -> list[str]:
    """Return the names of the parameters of a kind, by their default."""
    found = inspect.signature(cls).parameters.values()
    # The default `None` of one parameter stands for a number.
    usual = {type(None): float}
    kinds = {
        p.name: KINDS.get(p.name, usual.get(type(p.default), type(p.default)))
        for p in found
    }
    return [name for name, its_kind in kinds.items() if its_kind is kind]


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
            assert not (np.isnan(left) & ~np.isnan(right)).any()
        assert not all(np.isnan(output).all() for output in got)


@pytest.mark.parametrize(("cls", "name", "value"), NEWLY_REFUSED_INFINITIES)
def test_an_infinity_without_a_defined_result_is_refused(cls, name, value):
    with pytest.raises(ValueError, match=rf"{name} = {value} \(must be finite\)"):
        getattr(taflow.indicators, cls)(**{name: value})


def test_a_window_without_movement_does_not_refuse_an_infinity():
    close = np.r_[np.arange(100.0, 110.0), np.full(10, 110.0)]
    bands = taflow.indicators.BollingerBands(5, deviations_up=INFINITY)
    upper, middle, _ = outputs(bands.extend(close))
    assert np.isposinf(upper[4:14]).all()
    # Infinity times a deviation of 0, as in 0.1.2.
    assert np.isnan(upper[14:]).all()
    assert np.isfinite(middle[4:]).all()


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
        # A definition that changes in 1.0 writes a warning, which is no refusal.
        [sys.executable, "-W", "ignore::FutureWarning", "-c", script],
        capture_output=True,
        text=True,
        timeout=120,
    )
    assert (done.returncode, done.stderr) == (0, "")
    assert done.stdout == f"refused {5 * len(sizes)}\n"
