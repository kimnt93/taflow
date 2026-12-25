"""The made-up series that every indicator class runs on.

Only sums, products and roundings of uniform numbers are used: `exp`, `log`
and the normal distribution end in another last bit on another processor or
numpy, and the edge cases below would then not be the same everywhere.
"""

from __future__ import annotations

import inspect

import numpy as np

BARS = 320
LONG_BARS = 5_000
HOUR = 3_600_000_000_000
PRICES = ("open", "high", "low", "close", "benchmark")
# What people count or trade on a day: nothing on a day without trading.
QUANTITIES = (
    "volume",
    "advancing_volume",
    "declining_volume",
    "advancers",
    "decliners",
    "new_highs",
    "new_lows",
    "on_buy_signal_count",
    "above_moving_average_count",
    "universe_size",
)
# Not real numbers, so they hold no NaN and no infinity.
MARKS = ("timestamp", "new_session", "anchor", "condition", "entry", "exit")

# The series for an argument whose name is not the name of a series.
ARGUMENTS = {
    "input": "close",
    "values": "close",
    "prices": "close",
    "price": "close",
    "price0": "close",
    "price1": "benchmark",
    "equity": "close",
    "input0": "close",
    "input1": "benchmark",
    "left": "close",
    "right": "benchmark",
    "x": "close",
    "y": "benchmark",
    "a": "close",
    "b": "benchmark",
    "h": "high",
    "l": "low",
    "asset": "close",
    "dependent": "close",
    "predictor": "benchmark",
}

Series = dict[str, np.ndarray]


def make_market(rng: np.random.Generator, bars: int) -> Series:
    """Draw every input series: a market without any special bar."""

    def uniform(low: float, high: float) -> np.ndarray:
        return low + (high - low) * rng.random(bars)

    def count(low: int, high: int) -> np.ndarray:
        return rng.integers(low, high, bars).astype(np.float64)

    returns = uniform(-0.02, 0.02)
    benchmark_returns = 0.5 * returns + uniform(-0.012, 0.012)
    close = 100.0 * np.cumprod(1.0 + returns)
    opened = close * (1.0 + uniform(-0.01, 0.01))
    return {
        "open": opened,
        "high": np.maximum(opened, close) * (1.0 + uniform(0.0, 0.01)),
        "low": np.minimum(opened, close) * (1.0 - uniform(0.0, 0.01)),
        "close": close,
        "benchmark": 100.0 * np.cumprod(1.0 + benchmark_returns),
        "volume": count(100_000, 1_000_000),
        "advancing_volume": count(10_000, 90_000),
        "declining_volume": count(10_000, 90_000),
        "advancers": count(50, 400),
        "decliners": count(50, 400),
        "new_highs": count(0, 40),
        "new_lows": count(0, 40),
        "on_buy_signal_count": count(100, 400),
        "above_moving_average_count": count(100, 400),
        "universe_size": np.full(bars, 500.0),
        "periods": count(2, 31),
        "position": count(-1, 2),
        "change": uniform(-2.0, 2.0),
        "returns": returns,
        "benchmark_returns": benchmark_returns,
        "centered": uniform(-3.0, 3.0),
        "unit": uniform(-0.99, 0.99),
        "positive": uniform(1.0, 5.0),
        "timestamp": 1_700_000_000_000_000_000 + HOUR * np.arange(bars),
        "new_session": np.arange(bars) % 24 == 0,
        "anchor": np.arange(bars) % 64 == 0,
        "condition": rng.random(bars) < 0.15,
        "entry": rng.random(bars) < 0.1,
        "exit": rng.random(bars) < 0.1,
    }


def with_ties(market: Series) -> Series:
    """Round so roughly that equal neighbours are common."""
    steps = {key: 2.0 for key in PRICES} | {key: 50.0 for key in QUANTITIES}
    steps |= {"volume": 200_000.0, "new_highs": 10.0, "new_lows": 10.0}
    steps |= {"advancing_volume": 20_000.0, "declining_volume": 20_000.0}
    steps |= {"returns": 0.01, "benchmark_returns": 0.01, "periods": 1.0}
    return {
        key: values
        if key in MARKS
        else np.round(values / steps.get(key, 0.5)) * steps.get(key, 0.5)
        for key, values in market.items()
    }


def with_flat_prices(market: Series) -> Series:
    flat = {key: np.full(market[key].size, 100.0) for key in PRICES}
    still = ("change", "returns", "benchmark_returns")
    flat |= {key: np.zeros(market[key].size) for key in still}
    halves = ("centered", "unit", "positive")
    flat |= {key: np.full(market[key].size, 0.5) for key in halves}
    return market | flat


def with_no_volume(market: Series) -> Series:
    return market | {key: np.zeros(market[key].size) for key in QUANTITIES}


def with_two_decimals(market: Series) -> Series:
    return market | {key: np.round(market[key], 2) for key in PRICES}


def with_quiet_stretches(market: Series) -> Series:
    """Let two-decimal prices stand still in 24 of every 60 bars.

    A window without any move is 0 divided by 0 in many formulas, and the
    rounding left by the bars before it decides what a sliding sum makes of it.
    """
    bars = np.arange(market["close"].size)
    moves = bars % 60 < 36
    last = np.maximum.accumulate(np.where(moves, bars, 0))
    rounded = with_two_decimals(market)
    close = rounded["close"][last]
    quiet = {key: np.where(moves, rounded[key], close) for key in PRICES}
    return market | quiet | {"benchmark": rounded["benchmark"][last]}


def with_small_prices(market: Series) -> Series:
    return market | {key: market[key] * 1e-6 for key in PRICES}


def with_returns(market: Series) -> Series:
    """Give the classes of one or two price series returns instead."""
    returns = {"close": market["returns"]}
    return market | returns | {"benchmark": market["benchmark_returns"]}


def _changed(market: Series, inputs: list[str]) -> Series:
    return {key: market[key].copy() for key in inputs if key not in MARKS}


def with_value(
    market: Series, inputs: list[str], bars: tuple[int, ...], value: float
) -> Series:
    """Put one value on every input of some bars."""
    changed = _changed(market, inputs)
    for values in changed.values():
        values[list(bars)] = value
    return market | changed


def with_value_in_one(
    market: Series, inputs: list[str], value: float, last: int | None = None
) -> Series:
    """Put one value on one input at a time, spread over the first bars.

    Those are the bars before `last`, or the whole series without it.
    """
    changed = _changed(market, inputs)
    for number, values in enumerate(changed.values(), start=1):
        bars = last or values.size
        values[number * bars // (len(changed) + 1)] = value
    return market | changed


def input_names(cls: type, domain: str = "prices") -> list[str]:
    """Return the names of the input series of a class, in order.

    `domain` is the one of the registry: classes such as the inverse sine do
    not take prices.
    """
    narrow = {"unit": "unit", "positive": "positive", "centered": "centered"}
    narrow |= {"angle": "centered", "log_domain": "positive"}
    names = []
    _self, *arguments = inspect.signature(cls.extend).parameters.values()
    for argument in arguments:
        if argument.default is not argument.empty:
            continue
        key = argument.name.strip("_")
        key = ARGUMENTS.get(key, key)
        names.append(narrow.get(domain, key) if key == "close" else key)
    return names
