"""One indicator class on one series by every way to feed it (rule R1).

One `extend` over the whole series is the reference. Random chunks, one
`append` per bar and a replay after `reset` must give the same bits, and the
value that each `append` leaves must be the row of the reference.
"""

from __future__ import annotations

import inspect
from collections.abc import Iterator
from typing import Any

import candle_series
import market_series
import numpy as np
from bit_comparison import NONE, Part, as_outputs, compare, to_codes
from market_series import BARS, LONG_BARS, Series
from seeds import generator

Parameters = dict[str, Any]
CHECKS = ("chunks", "empty", "append", "value", "replay")
VARIES = "varies"
SPLITS = 2
# The first chunk of two: one that ends in the warm-up of most classes, and
# one after which a class can build its state again from the last bars only.
FIRST_CHUNKS = (5, 200)
CANDLE_INPUTS = ["open", "high", "low", "close"]
# Nearly all of a long series comes after its bad bars, of which this is the
# last one.
BAD_BAR = 100
AFTER_BARS = 1_000
TOGETHER = (1, 2, 3, 5)
APART = 3
DRAWS = 100
AVERAGE_TYPES = range(9)
EXTRA_PARAMETERS: dict[str, dict[str, Parameters]] = {
    # The default window of this class is longer than the series.
    "FracDiff": {"short": {"threshold": 0.01}},
    # The definitions that a keyword selects.
    "BarsSince": {"nan": {"before_first": "nan"}},
    "BreakOfStructureChangeOfCharacter": {
        f"swings-{length}": {"structure_from": "swings", "swing_length": length}
        for length in (1, 2, 5)
    },
    "FractalDimension": {
        f"returns-{period}": {"rescaled_range_of": "returns", "timeperiod": period}
        for period in (4, 20)
    },
    "HighestSince": {"nan": {"before_first": "nan"}},
    "LowestSince": {"nan": {"before_first": "nan"}},
    "OrderBlock": {
        f"candle-{outer}-{inner}": {
            "block": "candle",
            "swing_length": outer,
            "internal_length": inner,
            "atr_period": period,
            "threshold": threshold,
        }
        for outer, inner, period, threshold in ((50, 5, 200, 2.0), (3, 1, 5, 1.2))
    },
    "ProjectionBands": {
        f"bands-{period}": {"center": "bands", "period": period}
        for period in (1, 2, 20)
    },
    "FairValueGap": {
        f"zones-{most}": {"max_zones": most} for most in (1, 3)
    },
    "RollingCalmar": {
        f"fraction-{period}": {"basis": "fraction", "timeperiod": period}
        for period in (1, 2, 14)
    },
    "RollingRecoveryFactor": {
        f"fraction-{period}": {"basis": "fraction", "timeperiod": period}
        for period in (1, 2, 14)
    },
    "RollingVarianceRatio": {
        f"horizons-{q}": {"ratio_of": "horizons", "period": period, "q": q}
        for q, period in ((2, 4), (5, 30))
    },
    "SessionVolumeLevels": {
        f"bin-size-{size}": {"bin_size": size, "value_area": area}
        for size, area in ((0.01, 0.7), (0.5, 1.0), (50.0, 0.3))
    },
}


def distinct(
    series: dict[str, Series], names: list[str]
) -> dict[str, list[np.ndarray]]:
    """Return the inputs of a class by the name of the data.

    Data that is the same as the random one for this class, such as a day
    without volume for a class that takes only prices, is left out.
    """
    inputs = {key: [data[n] for n in names] for key, data in series.items()}
    random = inputs["random"]
    return {
        key: arrays
        for key, arrays in inputs.items()
        if key == "random"
        or any(
            not np.array_equal(a, b, equal_nan=a.dtype.kind == "f")
            for a, b in zip(arrays, random)
        )
    }


def signal_at_cut(cls: type, candles: Series) -> Series | None:
    """Return the candles around a late signal, with a bad bar before it.

    The signal is on the last bar of the longer first chunk. So the `value`
    that this chunk leaves must be the signal, not only the history.
    """
    prices = [candles[name] for name in CANDLE_INPUTS]
    signals = as_outputs(cls().extend(*prices).compute())[0]
    late = np.flatnonzero(signals[FIRST_CHUNKS[1] - 1 :])
    if not late.size:
        return None
    around = slice(late[0], late[0] + BARS)
    cut = {name: candles[name][around] for name in CANDLE_INPUTS}
    return market_series.with_value(cut, CANDLE_INPUTS, (BAD_BAR,), np.nan)


def make_series(cls: type, domain: str) -> dict[str, list[np.ndarray]]:
    """Return the inputs of a class by the name of the data."""
    rng = generator("market")
    market = market_series.make_market(rng, BARS)
    names = market_series.input_names(cls, domain)
    third = BARS // 3

    def on(bars: tuple[int, ...], value: float) -> Series:
        return market_series.with_value(market, names, bars, value)

    series = {
        "random": market,
        "ties": market_series.with_ties(market),
        "flat": market_series.with_flat_prices(market),
        "zero-volume": market_series.with_no_volume(market),
        "nan": on((third, third + 2, third + 10), np.nan),
        "nan-one-input": market_series.with_value_in_one(
            market, names, np.nan
        ),
        "nan-start": on((0, 1, 2), np.nan),
        "infinity": on((third, third + 2, 2 * third), np.inf),
        "infinity-one-input": market_series.with_value_in_one(
            market, names, np.inf
        ),
        "spike": on((4, third, 2 * third), 1e18),
        "spike-one-input": market_series.with_value_in_one(
            market, names, 1e18
        ),
    }
    long = market_series.make_market(generator("long"), LONG_BARS)
    series["long"] = long
    # Most patterns are rare, but any other class answers on each bar.
    after = {key: values[:AFTER_BARS] for key, values in long.items()}
    if names == CANDLE_INPUTS:
        rng = generator("candles")
        after = candle_series.make_candles(rng, LONG_BARS)
        series["candles"] = after
        series["harmonic"] = candle_series.make_harmonic_patterns()
        around = signal_at_cut(cls, after)
        if around:
            series["signal-at-cut"] = around
    for name, value in (("nan", np.nan), ("infinity", np.inf)):
        series[f"after-{name}"] = market_series.with_value(
            after, names, (BAD_BAR,), value
        )
    series["after-spike"] = market_series.with_value_in_one(
        after, names, 1e18, last=BAD_BAR
    )
    if "high" not in names:
        series["returns"] = market_series.with_returns(market)
    return distinct(series, names)


def _numbers(cls: type) -> tuple[list[str], list[str], dict[str, float]]:
    """Return the names of the periods and average types, and the fractions."""
    periods, types, fractions = [], [], {}
    for name, parameter in inspect.signature(cls.__init__).parameters.items():
        default = parameter.default
        if isinstance(default, bool) or not isinstance(default, (int, float)):
            continue
        if isinstance(default, float):
            fractions[name] = default
        elif "type" in name:
            types.append(name)
        else:
            periods.append(name)
    return periods, types, fractions


def _draw(
    cls: type,
    periods: list[str],
    fractions: dict[str, float],
    rng: np.random.Generator,
) -> Parameters:
    """Draw small parameters that the constructor takes."""
    for attempt in range(DRAWS):
        drawn: Parameters = {
            name: int(rng.integers(2, 13 + attempt)) for name in periods
        }
        for name, value in fractions.items():
            drawn[name] = round(value * rng.uniform(0.4, 1.0), 6)
        if accepted(cls, drawn):
            return drawn
    raise ValueError(f"{cls.__name__} takes none of {DRAWS} drawn choices")


def make_parameters(cls: type) -> dict[str, Parameters]:
    """Return the parameters of a class by the name of the choice."""
    periods, types, fractions = _numbers(cls)
    chosen: dict[str, Parameters] = {"default": {}}
    chosen |= EXTRA_PARAMETERS.get(cls.__name__, {})
    if periods:
        for size in TOGETHER:
            chosen[f"together-{size}"] = dict.fromkeys(periods, size)
    if len(periods) > 1 or fractions:
        rng = generator(f"parameters {cls.__name__}")
        for number in range(1, APART + 1):
            chosen[f"apart-{number}"] = _draw(cls, periods, fractions, rng)
    if types:
        for kind in AVERAGE_TYPES:
            chosen[f"average-{kind}"] = dict.fromkeys(types, kind)
    return chosen


def accepted(cls: type, parameters: Parameters) -> bool:
    """Tell whether the constructor takes the parameters."""
    try:
        cls(**parameters)
    except ValueError:
        return False
    return True


def varies(
    cls: type, choices: list[Parameters], series: dict[str, list[np.ndarray]]
) -> list[Part]:
    """Return nothing when some output changes on some series.

    A class that answers every bar with the same number, or with none, is the
    same on every way without a meaning.
    """
    constants = []
    for parameters in choices:
        for inputs in series.values():
            result = cls(**parameters).extend(*inputs).compute()
            for output in as_outputs(result):
                found = np.unique(output[np.isfinite(output)])
                if len(found) > 1:
                    return []
                constants.append(found[0] if len(found) else np.nan)
    still = np.array(constants, dtype=np.float64)
    text = "every output has one value or none"
    places = np.arange(len(still)).reshape(-1, 1)
    return [Part("", text, places, to_codes(still, ()))]


def split(bars: int, rng: np.random.Generator) -> Iterator[slice]:
    """Yield random chunks: single bars, short ones and up to half of it."""
    start = 0
    while start < bars:
        most = min(int(rng.choice([1, 2, 8, 40, 150, 1500])), bars // 2)
        stop = min(bars, start + int(rng.integers(1, most + 1)))
        yield slice(start, stop)
        start = stop


def _rows(values: list, outputs: tuple[np.ndarray, ...]) -> tuple:
    """Turn the value of each bar into arrays like those of `compute()`.

    A value is None during the warm-up. The arrays hold NaN there, or 0 where
    they are integers, which have no NaN.
    """
    if len(outputs) > 1:
        absent = (None,) * len(outputs)
        table = [absent if value is None else value for value in values]
        sizes = {len(value) for value in table}
        if sizes != {len(outputs)}:
            return (np.empty(0),) * max(sizes)
        columns = list(zip(*table))
    elif outputs[0].ndim == 2:
        absent = [None] * outputs[0].shape[1]
        columns = [[absent if value is None else value for value in values]]
    else:
        columns = [values]
    rows = tuple(np.array(column, dtype=np.float64) for column in columns)
    for row, output in zip(rows, outputs):
        if output.dtype.kind == "i":
            warm_up = np.logical_and.accumulate(np.isnan(row))
            row[warm_up] = 0.0
    return rows


def _as_float(outputs: tuple[np.ndarray, ...]) -> tuple[np.ndarray, ...]:
    return tuple(array.astype(np.float64) for array in outputs)


def _compare_values(
    values: list,
    rows: tuple[np.ndarray, ...],
    bulk: tuple[np.ndarray, ...],
    inputs: list[np.ndarray],
    where: str,
) -> list[Part]:
    """Compare the values of some bars with the rows of these bars."""
    parts = compare(_rows(values, bulk), rows, None, inputs, where)
    absent = np.array([value is None for value in values])
    for part in parts:
        # The arrays hold NaN for it, but None is another value.
        part.left[absent[part.bars[:, 0]]] = (NONE, 0)
    return parts


def _sized(state: Any, bars: int, where: str) -> list[Part]:
    if len(state) == bars:
        return []
    return [Part(where, f"length {len(state)} of {bars}")]


def _chunks(
    state: Any,
    inputs: list[np.ndarray],
    parts: list[slice],
) -> list[Any]:
    """Feed the chunks and return the value that each one leaves."""
    values = []
    for part in parts:
        state.extend(*[array[part] for array in inputs])
        values.append(state.value)
    return values


def run(
    cls: type, parameters: Parameters, inputs: list[np.ndarray]
) -> dict[str, list[Part]]:
    """Return for every check all that differs."""
    bars = len(inputs[0])
    whole = cls(**parameters)
    whole.extend(*inputs)
    bulk = as_outputs(whole.compute())
    rows = _as_float(bulk)
    found: dict[str, list[Part]] = {check: [] for check in CHECKS}

    def history(state: Any, where: str = "") -> list[Part]:
        parts = compare(as_outputs(state.compute()), bulk, None, inputs, where)
        return _sized(state, bars, where) + parts

    last = _rows([whole.value], bulk)
    whole.extend(*[array[:0] for array in inputs])
    found["empty"] = history(whole) + _compare_values(
        [whole.value], last, bulk, inputs, "value"
    )

    splits = [
        [slice(0, first), slice(first, bars)]
        for first in FIRST_CHUNKS
        if first < bars
    ]
    for number in range(SPLITS):
        rng = generator(f"split {number} {cls.__name__}")
        splits.append(list(split(bars, rng)))
    chunk_values = []
    for number, parts in enumerate(splits):
        state = cls(**parameters)
        values = _chunks(state, inputs, parts)
        ends = [part.stop - 1 for part in parts]
        found["chunks"] += history(state, f"split {number}")
        chunk_values += _compare_values(
            values,
            tuple(row[ends] for row in rows),
            bulk,
            inputs,
            f"split {number}",
        )

    ticked = cls(**parameters)
    values = []
    for bar in zip(*(array.tolist() for array in inputs)):
        ticked.append(*bar)
        values.append(ticked.value)
    found["append"] = history(ticked)
    ticks = _compare_values(values, rows, bulk, inputs, "append")
    found["value"] = ticks + chunk_values

    for state, where in ((whole, "after extend"), (ticked, "after append")):
        state.reset()
        found["replay"] += _sized(state, 0, where)
        found["replay"] += history(state.extend(*inputs), where)
    return found
