"""One mapped class against its TA-Lib function (rule R5).

The tolerance is the one of the registry comparison for TA-Lib. TA-Lib and
TAFlow get the same parameters: the TA-Lib defaults, edges and drawn ones.
"""

from __future__ import annotations

from functools import cache
from typing import Any

import candle_edges
import candle_series
import market_series
import numpy as np
import seeds
import talib
from bit_comparison import Part, as_outputs, compare
from indicator_paths import Parameters, distinct
from market_series import BARS, LONG_BARS
from seeds import generator
from talib import abstract

from scripts.verification.correctness import ATOL, RTOL
from scripts.verification.registry import Spec

CHECKS = ("talib", "talib-refuses", "taflow-refuses")
DRAWN = 5
LONGEST = 30
CANDLE_BARS = 40_000


@cache
def _candles(seed: int) -> dict[str, np.ndarray]:
    """Return the long series of one seed: it takes a while to draw."""
    return candle_series.make_candles(generator("candles"), CANDLE_BARS)


def make_series(spec: Spec) -> dict[str, list[np.ndarray]]:
    """Return the inputs of a class by the name of the data."""
    market = market_series.make_market(generator("market"), BARS)
    names = market_series.input_names(spec.cls, spec.domain)
    series = {
        "random": market,
        "ties": market_series.with_ties(market),
        "flat": market_series.with_flat_prices(market),
        "zero-volume": market_series.with_no_volume(market),
        "small-prices": market_series.with_small_prices(market),
        "two-decimals": market_series.with_two_decimals(market),
        "quiet": market_series.with_quiet_stretches(market),
        "long": market_series.make_market(generator("long"), LONG_BARS),
    }
    if names == ["open", "high", "low", "close"]:
        series["candles"] = _candles(seeds.ACTIVE)
        if spec.cls.__name__ in candle_edges.EDGES:
            series["edge"] = candle_edges.make_edge(spec.cls.__name__)
    return distinct(series, names)


def make_parameters(spec: Spec) -> dict[str, Parameters]:
    """Return TA-Lib parameters by the name of the choice.

    A parameter that the class does not have stays at its TA-Lib default.
    """
    defaults = dict(abstract.Function(spec.talib_name).info["parameters"])
    mapped = {k: v for k, v in defaults.items() if k in spec.talib_parameters}
    types = [name for name in mapped if "matype" in name]
    periods = [
        name
        for name, value in mapped.items()
        if isinstance(value, int) and name not in types
    ]
    fractions = [name for name in mapped if name not in (*types, *periods)]
    chosen: dict[str, Parameters] = {"default": defaults}
    if periods:
        for size in (1, 2):
            chosen[f"together-{size}"] = defaults | dict.fromkeys(
                periods, size
            )
    if len(periods) > 1:
        backwards = [defaults[name] for name in reversed(periods)]
        chosen["reversed"] = defaults | dict(zip(periods, backwards))
    for kind in range(9) if types else ():
        chosen[f"average-{kind}"] = defaults | dict.fromkeys(types, kind)
    if len(types) > 1:
        chosen["equal-periods"] = (
            defaults
            | dict.fromkeys(periods, 5)
            | {name: kind for kind, name in enumerate(types, start=1)}
        )
    if fractions:
        chosen["negative"] = defaults | dict.fromkeys(fractions, -1.0)
        chosen["raised"] = defaults | {k: 2 * defaults[k] for k in fractions}
    if mapped:
        rng = generator(f"parameters {spec.talib_name}")
        for number in range(1, DRAWN + 1):
            chosen[f"drawn-{number}"] = (
                defaults
                | {k: int(rng.integers(2, LONGEST + 1)) for k in periods}
                | {k: int(rng.integers(0, 9)) for k in types}
                | {
                    k: round(defaults[k] * rng.uniform(0.3, 1.0), 4)
                    for k in fractions
                }
            )
    return chosen


def _reference(
    spec: Spec, parameters: Parameters, inputs: list[np.ndarray]
) -> tuple[np.ndarray, ...] | None:
    try:
        result = getattr(talib, spec.talib_name)(*inputs, **parameters)
    except Exception as error:  # TA-Lib raises nothing narrower.
        if "TA_BAD_PARAM" not in str(error):
            raise
        return None
    return as_outputs(tuple(result) if isinstance(result, list) else result)


def _state(spec: Spec, parameters: Parameters) -> Any | None:
    known = spec.talib_parameters
    try:
        return spec.cls(
            **{known[k]: v for k, v in parameters.items() if k in known}
        )
    except ValueError:
        return None


def _enlarged(
    arrays: tuple[np.ndarray, ...], reference: tuple[np.ndarray, ...]
) -> tuple[np.ndarray, ...]:
    """Scale each output so that the largest of the reference is 1.

    The absolute tolerance is made for prices near 100. It would accept
    anything for a coin that costs a millionth.
    """
    factors = [1.0] * len(arrays)
    for place, array in enumerate(reference[: len(arrays)]):
        largest = np.abs(array[np.isfinite(array)]).max(initial=0.0)
        if 0.0 < largest < 1.0:
            factors[place] = 1.0 / largest
    return tuple(array * factor for array, factor in zip(arrays, factors))


def run(
    spec: Spec, parameters: Parameters, inputs: list[np.ndarray]
) -> dict[str, list[Part]]:
    """Return for every check all that differs from TA-Lib."""
    found: dict[str, list[Part]] = {check: [] for check in CHECKS}
    expected = _reference(spec, parameters, inputs)
    state = _state(spec, parameters)
    if expected is None and state is not None:
        text = "TA-Lib refuses the parameters, TAFlow not"
        found["talib-refuses"] = [Part("", text)]
    elif expected is not None and state is None:
        text = "TAFlow refuses the parameters, TA-Lib not"
        found["taflow-refuses"] = [Part("", text)]
    elif expected is not None and state is not None:
        actual = as_outputs(state.extend(*inputs).compute())
        if np.nanmax(np.abs(inputs[0])) < 1.0:
            actual, expected = (
                _enlarged(arrays, expected) for arrays in (actual, expected)
            )
        found["talib"] = compare(actual, expected, (RTOL, ATOL), inputs)
    return found
