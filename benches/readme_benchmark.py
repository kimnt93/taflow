#!/usr/bin/env python3
"""Measure the benchmark table of README.md.

    uv run python benches/readme_benchmark.py --core 2 --max-load 4

Every library gets the same NumPy arrays and gives an array for each output. The
outputs are compared before anything is timed. NumPy has no indicators: its column
holds what a user writes with cumulative sums, windows and a convolution. Wickra
returns a matrix of its own for several outputs; its time ends there.
"""

from __future__ import annotations

import argparse
import datetime
import gc
import importlib.metadata
import os
import platform
import random
import statistics
import sys
import time
from collections.abc import Callable
from pathlib import Path

# The libraries read these when they are imported.
for _variable in (
    "POLARS_MAX_THREADS",
    "RAYON_NUM_THREADS",
    "OMP_NUM_THREADS",
    "OPENBLAS_NUM_THREADS",
    "MKL_NUM_THREADS",
    "NUMBA_NUM_THREADS",
    "NUMEXPR_NUM_THREADS",
):
    os.environ[_variable] = "1"

import numpy as np  # noqa: E402 - after the number of threads is set
import pandas as pd  # noqa: E402
import pandas_ta_classic as ta  # noqa: E402
import polars as pl  # noqa: E402
import talib  # noqa: E402
import wickra  # noqa: E402

import taflow  # noqa: E402

SIZES = (1_000, 100_000)
LIBRARIES = ("taflow", "TA-Lib", "NumPy", "Polars", "pandas-ta-classic", "Wickra")
PACKAGES = ("taflow", "ta-lib", "numpy", "polars", "pandas-ta-classic", "wickra")
# TA-Lib and taflow add and remove values in a running variance. After 100,000 bars
# that differs by about 1e-8 from a fresh sum.
RELATIVE_TOLERANCE = 1e-7
# A recursive average forgets its first value. The largest share that is left of it
# after 500 bars is (25/27)**500, about 2e-17.
SETTLED = 500

Call = Callable[[np.ndarray, np.ndarray, np.ndarray], object]


def padded(values: np.ndarray, warm_up: int) -> np.ndarray:
    """Return the values behind a warm-up of NaN."""
    return np.concatenate((np.full(warm_up, np.nan), values))


def window_sum(values: np.ndarray, period: int) -> np.ndarray:
    """Return the sum of every full window."""
    total = np.cumsum(values)
    total[period:] -= total[:-period].copy()
    return total[period - 1 :]


def numpy_mean(close: np.ndarray, period: int) -> np.ndarray:
    return padded(window_sum(close, period) / period, period - 1)


def numpy_deviation(close: np.ndarray, period: int) -> np.ndarray:
    # Without the mean of the series the squares would lose digits.
    centred = close - close.mean()
    mean = window_sum(centred, period) / period
    square = window_sum(centred * centred, period) / period
    return padded(np.sqrt(np.maximum(square - mean * mean, 0.0)), period - 1)


def numpy_weighted(close: np.ndarray, period: int) -> np.ndarray:
    weights = np.arange(period, 0, -1) / (period * (period + 1) / 2)
    return padded(np.convolve(close, weights, "valid"), period - 1)


def numpy_maximum(values: np.ndarray, period: int) -> np.ndarray:
    windows = np.lib.stride_tricks.sliding_window_view(values, period)
    return padded(windows.max(axis=1), period - 1)


def numpy_bands(close: np.ndarray, period: int) -> tuple[np.ndarray, ...]:
    middle = numpy_mean(close, period)
    width = 2.0 * numpy_deviation(close, period)
    return middle + width, middle, middle - width


def numpy_stochastic(
    high: np.ndarray, low: np.ndarray, close: np.ndarray
) -> tuple[np.ndarray, ...]:
    highest = numpy_maximum(high, 14)[13:]
    lowest = -numpy_maximum(-low, 14)[13:]
    fast = 100.0 * (close[13:] - lowest) / (highest - lowest)
    slow = window_sum(fast, 3) / 3
    # TA-Lib and taflow start both lines on the same bar.
    return padded(slow[2:], 17), padded(window_sum(slow, 3) / 3, 17)


def pandas_ta(function: Callable, columns: tuple[int, ...] | None = None, **options):
    """Return a call from arrays to arrays, with the code of the library itself."""

    def call(*arrays: np.ndarray) -> object:
        frame = function(*map(pd.Series, arrays), talib=False, **options)
        if columns is None:
            return frame.to_numpy()
        return tuple(frame.iloc[:, column].to_numpy() for column in columns)

    return call


def polars(expression: Callable[[pl.Series], pl.Series]) -> Call:
    return lambda h, l, c: expression(pl.Series(c)).to_numpy()


# The indicators and the libraries were chosen before the first measurement. A library
# without a function for an indicator is left out of its row.
INDICATORS: dict[str, dict[str, Call]] = {
    "SimpleMovingAverage(20)": {
        "taflow": lambda h, l, c: taflow.SimpleMovingAverage(20).extend(c).compute(),
        "TA-Lib": lambda h, l, c: talib.SMA(c, 20),
        "NumPy": lambda h, l, c: numpy_mean(c, 20),
        "Polars": polars(lambda c: c.rolling_mean(20)),
        "pandas-ta-classic": lambda h, l, c: pandas_ta(ta.sma, length=20)(c),
        "Wickra": lambda h, l, c: np.asarray(wickra.SMA(20).batch(c)),
    },
    "ExponentialMovingAverage(20)": {
        "taflow": lambda h, l, c: (
            taflow.ExponentialMovingAverage(20).extend(c).compute()
        ),
        "TA-Lib": lambda h, l, c: talib.EMA(c, 20),
        "Polars": polars(lambda c: c.ewm_mean(span=20, adjust=False)),
        "pandas-ta-classic": lambda h, l, c: pandas_ta(ta.ema, length=20)(c),
        "Wickra": lambda h, l, c: np.asarray(wickra.EMA(20).batch(c)),
    },
    "WeightedMovingAverage(20)": {
        "taflow": lambda h, l, c: taflow.WeightedMovingAverage(20).extend(c).compute(),
        "TA-Lib": lambda h, l, c: talib.WMA(c, 20),
        "NumPy": lambda h, l, c: numpy_weighted(c, 20),
        "Polars": polars(
            lambda c: c.rolling_mean(20, weights=[float(w) for w in range(1, 21)])
        ),
        "pandas-ta-classic": lambda h, l, c: pandas_ta(ta.wma, length=20)(c),
        "Wickra": lambda h, l, c: np.asarray(wickra.WMA(20).batch(c)),
    },
    "RelativeStrengthIndex(14)": {
        "taflow": lambda h, l, c: taflow.RelativeStrengthIndex(14).extend(c).compute(),
        "TA-Lib": lambda h, l, c: talib.RSI(c, 14),
        "pandas-ta-classic": lambda h, l, c: pandas_ta(ta.rsi, length=14)(c),
        "Wickra": lambda h, l, c: np.asarray(wickra.RSI(14).batch(c)),
    },
    "MovingAverageConvergenceDivergence(12, 26, 9)": {
        "taflow": lambda h, l, c: (
            taflow.MovingAverageConvergenceDivergence(12, 26, 9).extend(c).compute()
        ),
        "TA-Lib": lambda h, l, c: talib.MACD(c, 12, 26, 9),
        "pandas-ta-classic": lambda h, l, c: pandas_ta(
            ta.macd, (0, 2, 1), fast=12, slow=26, signal=9
        )(c),
        "Wickra": lambda h, l, c: wickra.MACD(12, 26, 9).batch(c),
    },
    "BollingerBands(20, 2, 2)": {
        "taflow": lambda h, l, c: (
            taflow.BollingerBands(20, 2.0, 2.0).extend(c).compute()
        ),
        "TA-Lib": lambda h, l, c: talib.BBANDS(c, 20, 2.0, 2.0),
        "NumPy": lambda h, l, c: numpy_bands(c, 20),
        "pandas-ta-classic": lambda h, l, c: pandas_ta(
            ta.bbands, (2, 1, 0), length=20, std=2.0, ddof=0
        )(c),
        "Wickra": lambda h, l, c: wickra.BollingerBands(20, 2.0).batch(c),
    },
    "AverageTrueRange(14)": {
        "taflow": lambda h, l, c: taflow.AverageTrueRange(14).extend(h, l, c).compute(),
        "TA-Lib": lambda h, l, c: talib.ATR(h, l, c, 14),
        "pandas-ta-classic": pandas_ta(ta.atr, length=14),
        "Wickra": lambda h, l, c: np.asarray(wickra.ATR(14).batch(h, l, c)),
    },
    "RollingStandardDeviation(20)": {
        "taflow": lambda h, l, c: (
            taflow.RollingStandardDeviation(20).extend(c).compute()
        ),
        "TA-Lib": lambda h, l, c: talib.STDDEV(c, 20),
        "NumPy": lambda h, l, c: numpy_deviation(c, 20),
        "Polars": polars(lambda c: c.rolling_std(20, ddof=0)),
        "pandas-ta-classic": lambda h, l, c: pandas_ta(ta.stdev, length=20, ddof=0)(c),
        "Wickra": lambda h, l, c: np.asarray(wickra.StdDev(20).batch(c)),
    },
    "RollingMaximum(20)": {
        "taflow": lambda h, l, c: taflow.RollingMaximum(20).extend(c).compute(),
        "TA-Lib": lambda h, l, c: talib.MAX(c, 20),
        "NumPy": lambda h, l, c: numpy_maximum(c, 20),
        "Polars": polars(lambda c: c.rolling_max(20)),
    },
    "StochasticOscillator(14, 3, 0, 3, 0)": {
        "taflow": lambda h, l, c: (
            taflow.StochasticOscillator(14, 3, 0, 3, 0).extend(h, l, c).compute()
        ),
        "TA-Lib": lambda h, l, c: talib.STOCH(h, l, c, 14, 3, 0, 3, 0),
        "NumPy": numpy_stochastic,
        "pandas-ta-classic": pandas_ta(ta.stoch, (0, 1), k=14, d=3, smooth_k=3),
    },
}

# These start their recursive average with another value than TA-Lib and taflow.
OTHER_SEED = {
    ("ExponentialMovingAverage(20)", "Polars"),
    ("RelativeStrengthIndex(14)", "pandas-ta-classic"),
    ("MovingAverageConvergenceDivergence(12, 26, 9)", "pandas-ta-classic"),
    ("MovingAverageConvergenceDivergence(12, 26, 9)", "Wickra"),
    ("AverageTrueRange(14)", "pandas-ta-classic"),
    ("AverageTrueRange(14)", "Wickra"),
}
# This one leaves out the bars before the first full window, and starts the first line
# two bars before the second.
OTHER_WARM_UP = {("StochasticOscillator(14, 3, 0, 3, 0)", "pandas-ta-classic")}


def make_bars(size: int) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """Return the high, low and close of a random walk, always the same one."""
    random_numbers = np.random.default_rng(20)
    close = 100.0 * np.exp(np.cumsum(random_numbers.normal(0.0, 0.001, size)))
    spread = close * random_numbers.uniform(0.0002, 0.002, size)
    share = random_numbers.uniform(0.0, 1.0, size)
    return close + share * spread, close - (1.0 - share) * spread, close


def columns(output: object) -> np.ndarray:
    """Return one or more outputs as the columns of an array."""
    if hasattr(output, "tolist") and not isinstance(output, np.ndarray):
        output = np.asarray(output.tolist()).T
    # Bollinger Bands of Wickra have the deviation as a fourth output.
    return np.atleast_2d(np.asarray(output))[:3]


def difference(indicator: str, library: str, size: int) -> float:
    """Return the largest relative difference from taflow, or raise."""
    bars = make_bars(size)
    ours = columns(INDICATORS[indicator]["taflow"](*bars))
    theirs = columns(INDICATORS[indicator][library](*bars))
    pair = (indicator, library)
    where = f"{indicator}, {library}, {size:,} bars"
    if pair in OTHER_WARM_UP:
        missing = ours.shape[1] - theirs.shape[1]
        theirs = np.pad(theirs, ((0, 0), (missing, 0)), constant_values=np.nan)
        theirs[np.isnan(ours)] = np.nan
    if ours.shape != theirs.shape:
        raise AssertionError(f"{where}: {theirs.shape} instead of {ours.shape}")
    if pair in OTHER_SEED:
        ours, theirs = ours[:, SETTLED:], theirs[:, SETTLED:]
    if not np.array_equal(np.isnan(ours), np.isnan(theirs)):
        raise AssertionError(f"{where}: another warm-up")
    known = ~np.isnan(ours)
    # The scale of a line that crosses zero, or of a deviation close to it, is the
    # largest value of the line, not the single value.
    scale = np.nanmax(np.abs(ours), axis=1, keepdims=True)
    largest = float(np.max((np.abs(ours - theirs) / scale)[known]))
    if largest > RELATIVE_TOLERANCE:
        raise AssertionError(f"{where}: differs by {largest:.1e}")
    return largest


def check(sizes: tuple[int, ...] = SIZES) -> float:
    """Compare every library with taflow and return the largest difference."""
    return max(
        difference(indicator, library, size)
        for size in sizes
        for indicator, calls in INDICATORS.items()
        for library in calls
    )


def load() -> float:
    return os.getloadavg()[0]


def wait_for(limit: float, minutes: float) -> bool:
    """Wait until the load of one minute is below the limit."""
    end = time.monotonic() + minutes * 60
    lowest = load()
    while (now := load()) >= limit:
        lowest = min(lowest, now)
        if time.monotonic() > end:
            print(f"No quiet time. The lowest load was {lowest:.2f}.", file=sys.stderr)
            return False
        time.sleep(5)
    return True


def seconds(call: Callable[[], object], times: int) -> float:
    start = time.perf_counter_ns()
    for _ in range(times):
        call()
    return (time.perf_counter_ns() - start) / 1e9 / times


def measure(rounds: int, sample: float) -> tuple[dict, list[float]]:
    """Return the samples of each cell, in microseconds, and the loads.

    A cell is timed once in each round, in a new random order of the libraries. The
    number of calls of a sample is set in the warm-up, so that it takes long enough.
    """
    cells = {}
    for size in SIZES:
        bars = make_bars(size)
        for indicator, calls in INDICATORS.items():
            for library, call in calls.items():
                run = lambda call=call, bars=bars: call(*bars)  # noqa: E731
                run()
                times = max(1, round(sample / seconds(run, 3)))
                cells[indicator, size, library] = (run, times)
    samples = {cell: [] for cell in cells}
    loads = [load()]
    shuffle = random.Random(20).shuffle
    gc.disable()
    for _ in range(rounds):
        for size in SIZES:
            for indicator, calls in INDICATORS.items():
                order = list(calls)
                shuffle(order)
                for library in order:
                    run, times = cells[indicator, size, library]
                    samples[indicator, size, library].append(seconds(run, times) * 1e6)
        gc.collect()
        loads.append(load())
    gc.enable()
    return samples, loads


def measure_append(rounds: int) -> dict[str, float]:
    """Return the median time of `append` and `value` after the largest size."""
    size, more = SIZES[-1], 2_000
    high, low, close = make_bars(size + more)
    medians = {}
    for indicator in INDICATORS:
        name, _, rest = indicator.partition("(")
        values = [float(value) for value in rest.rstrip(")").split(", ")]
        state = getattr(taflow, name)(*[int(value) for value in values])
        three = name in ("AverageTrueRange", "StochasticOscillator")
        series = (high, low, close) if three else (close,)
        rows = list(zip(*(column[size:].tolist() for column in series)))
        samples = []
        for _ in range(rounds):
            state.reset().extend(*(column[:size] for column in series))
            start = time.perf_counter_ns()
            for row in rows:
                state.append(*row).value
            samples.append((time.perf_counter_ns() - start) / 1e3 / more)
        medians[indicator] = statistics.median(samples)
    return medians


def microseconds(value: float) -> str:
    return f"{value:,.0f}" if value >= 100 else f"{value:.3g}"


def table(medians: dict[tuple[str, int, str], float]) -> str:
    """Return the Markdown table. Bold: faster than taflow."""
    lines = [
        "| Indicator | Bars | " + " | ".join(LIBRARIES) + " |",
        "|---|---:|" + "---:|" * len(LIBRARIES),
    ]
    for indicator, calls in INDICATORS.items():
        name = indicator.partition("(")[0]
        for size in SIZES:
            ours = medians[indicator, size, "taflow"]
            row = []
            for library in LIBRARIES:
                if library not in calls:
                    row.append("-")
                    continue
                value = medians[indicator, size, library]
                text = microseconds(value)
                row.append(f"**{text}**" if value < ours else text)
            lines.append(f"| `{name}` | {size:,} | " + " | ".join(row) + " |")
    return "\n".join(lines)


def spread(samples: list[float]) -> float:
    """Return the distance of the quartiles as a share of the median."""
    low, middle, high = statistics.quantiles(samples, n=4)
    return (high - low) / middle


def processor() -> str:
    path = Path("/proc/cpuinfo")
    if path.is_file():
        for line in path.read_text().splitlines():
            if line.startswith("model name"):
                return line.partition(": ")[2]
    return platform.processor() or platform.machine()


def system() -> str:
    try:
        return platform.freedesktop_os_release()["PRETTY_NAME"]
    except OSError:
        return f"{platform.system()} {platform.release()}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--rounds", type=int, default=21)
    parser.add_argument("--sample", type=float, default=0.002, help="seconds")
    parser.add_argument("--core", type=int, help="run on this processor only")
    parser.add_argument("--max-load", type=float, help="wait for a load below this")
    parser.add_argument("--wait", type=float, default=180, help="minutes")
    parser.add_argument(
        "--commit", default="unknown", help="what taflow was built from"
    )
    options = parser.parse_args()

    largest = check()
    pairs = sum(len(calls) - 1 for calls in INDICATORS.values()) * len(SIZES)
    if options.core is not None:
        os.sched_setaffinity(0, {options.core})
    limit = options.max_load
    if limit is not None and not wait_for(limit, options.wait):
        return 75
    samples, loads = measure(options.rounds, options.sample)
    appends = measure_append(options.rounds)
    loads.append(load())

    medians = {cell: statistics.median(times) for cell, times in samples.items()}
    slower = sum(
        medians[indicator, size, library] < medians[indicator, size, "taflow"]
        for indicator, size, library in medians
    )
    print(table(medians))
    print(f"\ntaflow is slower in {slower} of {pairs} comparisons.")
    print(
        "Versions: "
        + ", ".join(
            f"{package} {importlib.metadata.version(package)}" for package in PACKAGES
        )
        + f", Python {platform.python_version()}. taflow commit: {options.commit}."
    )
    print(
        f"Machine: {processor()}, {system()}, one thread"
        f"{'' if options.core is None else f' on core {options.core}'}."
    )
    print(f"Date: {datetime.datetime.now(datetime.timezone.utc):%Y-%m-%d %H:%M} UTC.")
    print(
        f"Outputs agree: the largest relative difference is {largest:.1e}, "
        f"the limit is {RELATIVE_TOLERANCE:.0e}."
    )
    print(
        f"{options.rounds} rounds. One append and value after {SIZES[-1]:,} bars: "
        f"{min(appends.values()):.2f} to {max(appends.values()):.2f} microseconds."
    )
    print(f"Load: {min(loads):.2f} to {max(loads):.2f}.")
    counts = limit is None or max(loads) < limit
    if not counts:
        print(f"This run does not count: the load reached {limit}.")

    print("\n| Cell | Median | Quartile distance |\n|---|---:|---:|")
    for (indicator, size, library), times in samples.items():
        median = microseconds(medians[indicator, size, library])
        print(f"| {indicator}, {size:,}, {library} | {median} | {spread(times):.1%} |")
    print("\n| Append | Microseconds |\n|---|---:|")
    for indicator, median in appends.items():
        print(f"| {indicator} | {median:.3f} |")
    print("\nLoads: " + " ".join(f"{value:.2f}" for value in loads))
    return 0 if counts else 1


if __name__ == "__main__":
    sys.exit(main())
