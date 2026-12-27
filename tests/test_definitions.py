"""The definitions that a keyword selects, and the warnings before 1.0.

`crates/taflow-core/tests/definitions` and `crates/taflow-metrics/tests/definitions`
hold the rules and compare them with a search. Here are the numbers that a user
sees, other libraries, and what only Python has: keywords, warnings and types.
"""

from __future__ import annotations

import compileall
import shutil
import subprocess
import sys
import threading
import time
import warnings
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Any, Callable, NamedTuple

import numpy as np
import pandas as pd
import polars as pl
import pyarrow as pa
import pytest
import taflow
import taflow.metrics
import wickra
from smartmoneyconcepts import smc
from taflow.op import SessionFlags, TAPipeline

NAN = float("nan")


class Choice(NamedTuple):
    """A class whose definition changes, on a series that shows it."""

    cls: type
    settings: dict[str, Any]
    keyword: str
    new: Any
    kept: Any
    inputs: tuple[Any, ...]
    new_result: Any
    kept_result: Any

    @property
    def feed(self) -> str:
        is_metric = self.cls.__module__.startswith("taflow.metrics")
        return "from_equity" if is_metric else "extend"

    def result(self, **keywords: Any) -> tuple[np.ndarray, ...]:
        state = getattr(self.cls(**self.settings, **keywords), self.feed)(*self.inputs)
        result = state.compute()
        columns = result if isinstance(result, tuple) else (result,)
        return tuple(np.asarray(column, dtype=np.float64) for column in columns)


def _swings() -> tuple[list[float], ...]:
    prices = [10.0, 9, 8, 10, 12, 11, 9, 11, 14, 13, 12, 15]
    return (prices,) * 3


def _events(rows: dict[int, tuple[float, ...]]) -> tuple[list[float], ...]:
    table = [rows.get(bar, (NAN,) * 4) for bar in range(12)]
    return tuple(map(list, zip(*table)))


def _on_the_last_bar(bars: int, *values: float) -> tuple[list[float], ...]:
    return tuple([NAN] * (bars - 1) + [value] for value in values)


# High, low, close and volume. The low of the seventh bar comes before a move to 14.2.
BLOCK_BARS = (
    [10.2, 11.2, 12.2, 12.2, 11.2, 10.2, 9.2, 9.7, 11.2, 12.7, 14.2, 14.1],
    [9.8, 9.8, 10.8, 10.8, 9.8, 8.8, 8.3, 8.4, 9.3, 10.8, 12.3, 12.8],
    [10.0, 11.0, 12.0, 11.0, 10.0, 9.0, 8.5, 9.5, 11.0, 12.5, 14.0, 13.0],
    [float(volume) for volume in range(100, 112)],
)

# Two drawdowns, of 5% and of 10%. The product of the two returns between them is
# less than 1 by its last digit.
REGAINED = [100.0, 95.0, 100.0, 90.0, 105.0]
CHOICES = [
    Choice(
        taflow.BarsSince,
        {},
        "before_first",
        "nan",
        "zero",
        ([False, False, True, False],),
        [NAN, NAN, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
    ),
    Choice(
        taflow.SessionVolumeLevels,
        {},
        "bin_size",
        1.0,
        None,
        (
            [101.0, 200.0],
            [100.0, 199.0],
            [100.5, 199.5],
            [1.0, 1e6],
            [True, False],
        ),
        ([100.5, 199.5], [100.5, 199.5], [100.5, 199.5]),
        (
            [100.0 + 12.5 / 24, 100.0 + 23.5 / 24],
            [100.0 + 12.5 / 24, 100.0 + 23.5 / 24],
            [100.0 + 12.5 / 24, 100.0 + 23.5 / 24],
        ),
    ),
    Choice(
        taflow.RollingCalmar,
        {"timeperiod": 4},
        "basis",
        "fraction",
        "absolute",
        ([100.0, 110.0, 99.0, 120.0],),
        [NAN, NAN, NAN, (0.1 - 0.1 + 21.0 / 99.0) / 3.0 / 0.1],
        [NAN, NAN, NAN, 1072.5],
    ),
    Choice(
        taflow.RollingRecoveryFactor,
        {"timeperiod": 4},
        "basis",
        "fraction",
        "absolute",
        ([100.0, 110.0, 99.0, 120.0],),
        [NAN, NAN, NAN, 2.0],
        [NAN, NAN, NAN, 200.0],
    ),
    Choice(
        taflow.RollingVarianceRatio,
        {"period": 5, "q": 2},
        "ratio_of",
        "horizons",
        "series",
        ([0.0, 1.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 0.0, 1.0]),
        [NAN, NAN, NAN, NAN, 2.0 / 27.0],
        [NAN, NAN, NAN, NAN, 1.5],
    ),
    Choice(
        taflow.BreakOfStructureChangeOfCharacter,
        {"swing_length": 2},
        "structure_from",
        "swings",
        "bars",
        _swings(),
        _events({10: (1.0, NAN, 12.0, NAN), 11: (NAN, NAN, 12.0, 1.0)}),
        _events({}),
    ),
    Choice(
        taflow.HighestSince,
        {},
        "before_first",
        "nan",
        "start",
        ([False, False, True, False], [9.0, 5.0, 3.0, 4.0]),
        [NAN, NAN, 3.0, 4.0],
        [9.0, 9.0, 3.0, 4.0],
    ),
    Choice(
        taflow.LowestSince,
        {},
        "before_first",
        "nan",
        "start",
        ([False, False, True, False], [5.0, 9.0, 7.0, 6.0]),
        [NAN, NAN, 7.0, 6.0],
        [5.0, 5.0, 7.0, 6.0],
    ),
    Choice(
        taflow.ProjectionBands,
        {"period": 5},
        "center",
        "bands",
        "mean",
        ([101.0, 102.0, 103.0, 104.0, 105.0],),
        [NAN, NAN, NAN, NAN, 105.0],
        [NAN, NAN, NAN, NAN, 103.0],
    ),
    Choice(
        taflow.FractalDimension,
        {"timeperiod": 4},
        "rescaled_range_of",
        "returns",
        "prices",
        ([100.0, 110.0, 100.0, 110.0, 100.0],),
        [NAN, NAN, NAN, NAN, 2.0],
        [NAN, NAN, NAN, 2.0, 2.0],
    ),
    Choice(
        taflow.OrderBlock,
        {
            "swing_length": 2,
            "internal_length": 1,
            "atr_period": 2,
            "threshold": 9.0,
        },
        "block",
        "candle",
        "leg",
        BLOCK_BARS,
        _on_the_last_bar(12, 1.0, 9.2, 8.3, 106.0, NAN),
        _on_the_last_bar(12, 1.0, 14.2, 8.3, 107.0, NAN),
    ),
    Choice(
        taflow.metrics.AverageDrawdown,
        {},
        "peak_tolerance",
        "rounding",
        "zero",
        (REGAINED,),
        (0.05 + 0.1) / 2,
        0.1,
    ),
    Choice(
        taflow.metrics.ConditionalDrawdownAtRisk,
        {"confidence": 0.5},
        "peak_tolerance",
        "rounding",
        "zero",
        (REGAINED,),
        (0.05 + 0.1) / 2,
        0.1,
    ),
]
each_choice = pytest.mark.parametrize(
    "choice", CHOICES, ids=[choice.cls.__name__ for choice in CHOICES]
)


@each_choice
def test_each_definition_gives_its_numbers(choice: Choice) -> None:
    for value, expected in (
        (choice.new, choice.new_result),
        (choice.kept, choice.kept_result),
    ):
        columns = expected if isinstance(expected, tuple) else (expected,)
        for got, wanted in zip(
            choice.result(**{choice.keyword: value}), columns, strict=True
        ):
            np.testing.assert_allclose(got, wanted, rtol=1e-12)


@each_choice
def test_each_series_shows_the_change(choice: Choice) -> None:
    results = [
        choice.result(**{choice.keyword: value}) for value in (choice.new, choice.kept)
    ]
    assert not np.array_equal(*results, equal_nan=True)


@each_choice
def test_without_the_keyword_nothing_changes(choice: Choice) -> None:
    with pytest.warns(FutureWarning):
        today = choice.result()
    chosen = choice.result(**{choice.keyword: choice.kept})
    assert [a.tobytes() for a in today] == [a.tobytes() for a in chosen]


@each_choice
def test_a_change_is_announced_where_the_class_is_made(choice: Choice) -> None:
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("default")
        for _ in range(3):
            choice.cls(**choice.settings)
    (warning,) = caught
    assert warning.category is FutureWarning
    assert warning.filename == __file__
    line = open(__file__, encoding="utf-8").readlines()[warning.lineno - 1]
    assert "choice.cls(**choice.settings)" in line
    text = str(warning.message)
    assert text.startswith(choice.cls.__name__)
    assert "from taflow 1.0" in text
    assert f"{choice.keyword}={choice.kept!r}" in text
    if isinstance(choice.new, str):
        assert f"{choice.keyword}={choice.new!r}" in text


@each_choice
def test_none_counts_as_not_given(choice: Choice) -> None:
    if choice.kept is None:
        pytest.skip("None is a choice of its own")
    with pytest.warns(FutureWarning, match=choice.keyword):
        choice.cls(**choice.settings, **{choice.keyword: None})


@each_choice
def test_a_chosen_definition_is_silent(choice: Choice) -> None:
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        for value in (choice.new, choice.kept):
            choice.result(**{choice.keyword: value})


@each_choice
def test_the_warning_names_the_caller_of_a_subclass(choice: Choice) -> None:
    class Mine(choice.cls):  # type: ignore[name-defined]
        pass

    with pytest.warns(FutureWarning) as caught:
        Mine(**choice.settings)
    assert caught[0].filename == __file__


@each_choice
def test_an_unknown_definition_is_refused(choice: Choice) -> None:
    if not isinstance(choice.new, str):
        pytest.skip("the keyword is a number")
    with pytest.raises(ValueError) as refused:
        choice.cls(**choice.settings, **{choice.keyword: "other"})
    for name in (choice.keyword, choice.new, choice.kept, "other"):
        assert name in str(refused.value)


def test_a_pipeline_adds_no_warning() -> None:
    prices = np.array([100.0, 110.0, 99.0, 120.0])
    pipe = TAPipeline()
    with pytest.warns(FutureWarning) as caught:
        state = taflow.RollingRecoveryFactor(4)
        pipe.output("factor", pipe.indicator("f", state, pipe.source("equity")))
        metrics = taflow.metrics.MetricPipeline()
        metrics.add("depth", taflow.metrics.AverageDrawdown())
        assert pipe.extend({"equity": prices})["factor"][-1] == pytest.approx(200.0)
        assert metrics.from_equity(prices).compute()["depth"] == pytest.approx(0.1)
    assert [warning.filename for warning in caught] == [__file__] * 2


# BarsSince


def test_a_missing_condition_is_not_true_before_a_first_one() -> None:
    condition = [NAN, 1.0, NAN, 0.0]
    for state, expected in (
        (taflow.BarsSince(before_first="nan"), [NAN, 0.0, 1.0, 2.0]),
        (taflow.BarsSince(before_first="zero"), [0.0, 0.0, 0.0, 1.0]),
    ):
        np.testing.assert_array_equal(state.extend(condition).compute(), expected)
        state.reset()
        for value in condition:
            state.append(value)
        np.testing.assert_array_equal(state.compute(), expected)


# SessionVolumeLevels


@pytest.mark.parametrize("bin_size", [NAN, np.inf, -np.inf, 0.0, -1.0])
def test_a_bin_size_must_be_a_finite_number_above_zero(bin_size: float) -> None:
    with pytest.raises(ValueError, match="bin_size"):
        taflow.SessionVolumeLevels(bin_size=bin_size)


def test_bins_and_a_bin_size_are_refused_together() -> None:
    with pytest.raises(ValueError, match="bins has no effect with bin_size"):
        taflow.SessionVolumeLevels(10, bin_size=1.0)
    assert taflow.SessionVolumeLevels(10, bin_size=None).value is None


def test_a_bar_without_a_volume_or_a_price_books_nothing() -> None:
    state = taflow.SessionVolumeLevels(bin_size=1.0)
    state.append(5.0, 4.0, 4.5, 0.0, True)
    assert np.isnan(state.value).all()
    state.append(5.0, 4.0, 4.5, 1.0, False)
    for close, volume in ((9.5, NAN), (9.5, np.inf), (9.5, -3.0), (NAN, 9.0)):
        state.append(close, close, close, volume, False)
        assert state.value == (4.5, 4.5, 4.5)
    # 2**53 bins from 0 the next bin has no number of its own.
    state.append(1e16, 1e16, 1e16, 9.0, False)
    assert state.value == (4.5, 4.5, 4.5)


# ActiveZoneList


def _two_zones() -> taflow.ActiveZoneList:
    zones = taflow.ActiveZoneList()
    zones.add(11.0, 10.0)
    zones.add(21.0, 20.0)
    return zones


def test_each_zone_has_a_flag() -> None:
    zones = _two_zones()
    assert zones.advance_flags(20.5).tolist() == [False, True]
    assert len(zones) == 1
    # The one that is left leaves for its age: the price did not take it.
    assert zones.advance_flags(10.5, max_age=1).tolist() == [False]
    assert len(zones) == 0
    assert zones.advance_flags(10.5).tolist() == []


def test_advance_announces_the_flags_and_keeps_its_result() -> None:
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("default")
        for zones in (_two_zones(), _two_zones()):
            assert zones.advance(20.5).tolist() == [False]
    (warning,) = caught
    assert warning.category is FutureWarning
    assert warning.filename == __file__
    assert "advance_flags()" in str(warning.message)
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        _two_zones().advance_flags(20.5)


# RollingCalmar and RollingRecoveryFactor


def _equity(bars: int) -> np.ndarray:
    returns = np.random.default_rng(23).normal(0.0004, 0.01, bars)
    return 1_000.0 * np.cumprod(1.0 + returns)


def test_recovery_is_that_of_wickra() -> None:
    equity, period = _equity(400), 30
    state = taflow.RollingRecoveryFactor(period, basis="fraction").extend(equity)
    windows = np.lib.stride_tricks.sliding_window_view(equity, period)
    expected = [wickra.RecoveryFactor().batch(window)[-1] for window in windows]
    np.testing.assert_allclose(state.compute()[period - 1 :], expected, rtol=1e-12)


def test_calmar_is_that_of_wickra() -> None:
    equity, period = _equity(400), 30
    state = taflow.RollingCalmar(period, basis="fraction").extend(equity)
    returns = equity[1:] / equity[:-1] - 1.0
    expected = wickra.CalmarRatio(period=period - 1).batch(returns)
    np.testing.assert_allclose(state.compute()[1:], expected, rtol=1e-9)


def test_the_scale_of_the_equity_does_not_matter() -> None:
    equity = _equity(300)
    for cls in (taflow.RollingCalmar, taflow.RollingRecoveryFactor):
        first = cls(20, basis="fraction").extend(equity).compute()
        twice = cls(20, basis="fraction").extend(2.0 * equity).compute()
        np.testing.assert_array_equal(first, twice)
        tenth = cls(20, basis="fraction").extend(0.1 * equity).compute()
        np.testing.assert_allclose(first, tenth, rtol=1e-11)


@pytest.mark.parametrize("cls", [taflow.RollingCalmar, taflow.RollingRecoveryFactor])
def test_a_window_without_a_fraction_has_no_ratio(cls: type) -> None:
    def last(*equity: float) -> float | None:
        return cls(3, basis="fraction").extend(equity).value

    assert last(1.0, 2.0, 3.0) == 0.0
    assert last(2.0, 2.0, 2.0) == 0.0
    for equity in ((0.0, 1.0, 2.0), (-1.0, 1.0, 2.0), (1.0, NAN, 2.0)):
        assert last(*equity) is None
    assert last(1.0, 2.0, np.inf) is None


# SessionFlags

LARGE = 10**18


@pytest.mark.parametrize(
    "ids",
    [
        [LARGE, LARGE + 1, LARGE + 1],
        (LARGE, LARGE + 1, LARGE + 1),
        np.array([LARGE, LARGE + 1, LARGE + 1]),
        np.array([LARGE, LARGE + 1, LARGE + 1], dtype=np.uint64),
        np.array([LARGE, LARGE + 1, LARGE + 1], dtype=object),
        np.array([[LARGE, 0], [LARGE + 1, 0], [LARGE + 1, 0]])[:, 0],
        pd.Series([LARGE, LARGE + 1, LARGE + 1]),
        [2**63 + 1, -1, -1],
        [2**64, 2**64 + 1, 2**64 + 1],
        np.array([1, 2, 2], dtype=np.int8),
        np.array([1, 2, 2], dtype=">u4"),
    ],
    ids=str,
)
def test_integer_sessions_are_compared_exactly(ids: Any) -> None:
    assert SessionFlags(ids).tolist() == [True, True, False]


@pytest.mark.parametrize(
    ("ids", "expected"),
    [
        ([], []),
        ([1.0, 1.0, NAN, NAN, 2.0], [True, False, True, True, True]),
        ([float(LARGE), LARGE + 1], [True, False]),
        ([True, True, False], [True, False, True]),
        (["1", "1.0", "2"], [True, False, True]),
        ([0.0, -0.0], [True, False]),
        ([1, None, None], [True, True, True]),
    ],
    ids=str,
)
def test_other_sessions_are_compared_as_before(ids: Any, expected: list) -> None:
    assert SessionFlags(ids).tolist() == expected


DATES = pd.Series(np.array([LARGE, LARGE + 1, LARGE + 1]).view("M8[ns]"))


@pytest.mark.parametrize(
    "ids",
    [
        DATES.dt.tz_localize("UTC"),
        # In New York the same three times have other digits, not another order.
        DATES.dt.tz_localize("UTC").dt.tz_convert("America/New_York"),
        DATES.astype("timestamp[ns][pyarrow]"),
        pd.Series([LARGE, LARGE + 1, LARGE + 1]).astype("category"),
        pa.array([LARGE, LARGE + 1, LARGE + 1]),
        pa.array(DATES),
    ],
    ids=["UTC", "New York", "pandas of pyarrow", "category", "pyarrow", "dates"],
)
def test_sessions_of_every_column_are_compared_exactly(ids: Any) -> None:
    assert SessionFlags(ids).tolist() == [True, True, False]


def test_a_null_of_pyarrow_rounds_no_other_session() -> None:
    ids = pa.array([LARGE, LARGE + 1, LARGE + 1, None, None])
    assert SessionFlags(ids).tolist() == [True, True, False, True, True]


# FairValueGap


def test_the_oldest_gap_gives_way_to_a_new_one() -> None:
    # A gap up from 10 to 20, one down from 100 to 50, and a bar that comes back
    # to the first one only.
    candles = np.array(
        [
            [10.0, 10.0, 10.0, 10.0],
            [10.0, 15.0, 10.0, 15.0],
            [25.0, 25.0, 20.0, 20.0],
            [100.0, 100.0, 100.0, 100.0],
            [100.0, 100.0, 90.0, 90.0],
            [50.0, 50.0, 50.0, 50.0],
            [40.0, 40.0, 20.0, 40.0],
        ]
    ).T
    results = {}
    with warnings.catch_warnings():
        warnings.simplefilter("error")
        for most in (None, 2, 1):
            state = taflow.FairValueGap(max_zones=most).extend(*candles)
            results[most] = state.compute()
        results["today"] = taflow.FairValueGap().extend(*candles).compute()
    np.testing.assert_array_equal(results[None][0], [NAN, NAN, 1, NAN, NAN, -1, NAN])
    np.testing.assert_array_equal(results[None][3], [NAN] * 6 + [1.0])
    for most in ("today", 2):
        np.testing.assert_array_equal(results[most], results[None])
    np.testing.assert_array_equal(results[1][:3], results[None][:3])
    assert np.isnan(results[1][3]).all()
    with pytest.raises(ValueError, match="max_zones"):
        taflow.FairValueGap(max_zones=0)


# BreakOfStructureChangeOfCharacter


@pytest.mark.parametrize("tick", [None, 0.25])
@pytest.mark.parametrize("length", [1, 2, 5])
def test_each_break_of_smartmoneyconcepts_is_an_event(
    length: int, tick: float | None
) -> None:
    rng = np.random.default_rng(length)
    close = 100.0 + np.cumsum(rng.normal(0.0, 1.0, 3_000))
    high = close + rng.uniform(0.0, 1.0, 3_000)
    low = close - rng.uniform(0.0, 1.0, 3_000)
    if tick is not None:
        # Prices in ticks have many equal highs and lows beside each other.
        high, low, close = (np.round(x / tick) * tick for x in (high, low, close))
    state = taflow.BreakOfStructureChangeOfCharacter(length, structure_from="swings")
    bos, _, level, _ = state.extend(high, low, close).compute()

    swings = taflow.SwingHighLow(length).extend(high, low).compute()
    # Of each run of highs, or of lows, only the strongest, as in the library: the
    # bar of the run, and that swing.
    runs: list[tuple[int, int, float, float]] = []
    for bar in np.flatnonzero(~np.isnan(swings[0])):
        kind, price = swings[0][bar], swings[1][bar]
        if not runs or runs[-1][2] != kind:
            runs.append((bar, bar, kind, price))
        elif (price - runs[-1][3]) * kind > 0.0:
            runs[-1] = (runs[-1][0], bar, kind, price)
    marks = np.full((2, 3_000), np.nan)
    for _, bar, kind, price in runs:
        marks[:, bar - length] = kind, price
    frame = pd.DataFrame({"open": close, "high": high, "low": low, "close": close})
    table = pd.DataFrame({"HighLow": marks[0], "Level": marks[1]})
    theirs = smc.bos_choch(frame.assign(volume=1.0), table)["BOS"].to_numpy()

    # It marks the second of the four swings. TAFlow marks the bar that confirms the
    # fourth one, or an earlier one of its run that completes the structure.
    at = [bar - length for _, bar, _, _ in runs]
    seconds = np.flatnonzero(~np.isnan(theirs))
    assert len(seconds) > 5
    for second in seconds:
        place = at.index(second)
        first, last, _, _ = runs[place + 2]
        found = first + np.flatnonzero(~np.isnan(bos[first : last + 1]))
        assert len(found) == 1
        assert bos[found[0]] == theirs[second]
        assert level[found[0]] == marks[1][second]


# RollingVarianceRatio


@pytest.mark.parametrize(("period", "q"), [(60, 2), (12, 4), (30, 7)])
def test_the_variance_ratio_is_that_of_wickra(period: int, q: int) -> None:
    rng = np.random.default_rng(q)
    a, b = 100.0 + np.cumsum(rng.normal(size=(2, 500)), axis=1)
    state = taflow.RollingVarianceRatio(period, q, ratio_of="horizons").extend(a, b)
    expected = wickra.VarianceRatio(period=period, q=q).batch(a, b)
    np.testing.assert_allclose(state.compute(), expected, rtol=1e-9)


def test_a_horizon_needs_two_bars_and_a_window_for_them() -> None:
    for period, q, name in ((60, 1, "q"), (5, 4, "period")):
        assert len(taflow.RollingVarianceRatio(period, q, ratio_of="series")) == 0
        with pytest.raises(ValueError, match=name):
            taflow.RollingVarianceRatio(period, q, ratio_of="horizons")


# AverageDrawdown and ConditionalDrawdownAtRisk


def test_a_loss_of_one_tick_is_a_drawdown() -> None:
    equity = np.full(5_000, 99_999.99)
    equity[:2] = 99_999.0, 100_000.0
    for cls in (
        taflow.metrics.AverageDrawdown,
        taflow.metrics.ConditionalDrawdownAtRisk,
    ):
        found = [
            cls(peak_tolerance=tolerance).from_equity(equity).value
            for tolerance in ("rounding", "zero")
        ]
        assert found[0] == found[1] == pytest.approx(1e-7, rel=1e-6)


# A condition that runs Python code


@pytest.mark.parametrize("before_first", ["zero", "nan"])
@pytest.mark.parametrize("asked", ["__bool__", "__eq__"])
def test_a_condition_may_use_its_own_counter(asked: str, before_first: str) -> None:
    def use_the_counter() -> None:
        seen.append((counter.value, len(counter), counter.compute().tolist()))
        counter.reset().extend([True, False]).append(False)

    class Condition:
        def __bool__(self) -> bool:
            if asked == "__bool__":
                use_the_counter()
            return True

        def __eq__(self, other: object) -> bool:
            if asked == "__eq__":
                use_the_counter()
            return True

    seen: list[Any] = []
    counter = taflow.BarsSince(before_first=before_first).extend([True, False])
    counter.append(Condition())
    if asked == "__eq__" and before_first == "zero":  # It asks only for the truth value.
        assert seen == []
        assert counter.compute().tolist() == [0.0, 1.0, 0.0]
    else:
        assert seen == [(1.0, 2, [0.0, 1.0])]
        assert counter.compute().tolist() == [0.0, 1.0, 2.0, 0.0]


@pytest.mark.parametrize("before_first", ["zero", "nan"])
def test_threads_may_share_a_counter(before_first: str) -> None:
    class Condition:
        def __bool__(self) -> bool:
            time.sleep(0)  # Lets another thread run.
            return True

        def __eq__(self, other: object) -> bool:
            time.sleep(0)
            return True

    counter = taflow.BarsSince(before_first=before_first)
    _in_threads(lambda: [counter.append(Condition()) for _ in range(200)])
    assert counter.compute().tolist() == [0.0] * 800


def _in_threads(work: Callable[[], object], count: int = 4) -> None:
    with ThreadPoolExecutor(count) as pool:
        for done in [pool.submit(work) for _ in range(count)]:
            done.result()


# Session ids, one of them missing


def _objects(*ids: Any) -> np.ndarray:
    array = np.empty(len(ids), dtype=object)
    array[:] = ids
    return array


@pytest.mark.parametrize("large", [LARGE, 2**63 + 2**20, 2**70], ids=str)
@pytest.mark.parametrize("missing", [None, NAN, np.float32(NAN)], ids=repr)
@pytest.mark.parametrize("container", [list, tuple, lambda ids: _objects(*ids)])
def test_a_missing_session_rounds_no_other(
    container: Callable[[list], Any], missing: Any, large: int
) -> None:
    ids = [large, large + 1, large + 1, missing, missing, large + 1, large]
    expected = [True, True, False, True, True, True, True]
    assert SessionFlags(container(ids)).tolist() == expected
    assert SessionFlags(container([missing, *ids])).tolist() == [True, *expected]


@pytest.mark.parametrize("dtype", ["Int64", "UInt64"])
@pytest.mark.parametrize(
    "column",
    [
        lambda ids, dtype: pd.Series(ids, dtype=dtype),
        lambda ids, dtype: pd.Index(ids, dtype=dtype),
        lambda ids, dtype: pl.Series(ids, dtype=getattr(pl, dtype)),
    ],
    ids=["pandas", "pandas index", "polars"],
)
def test_a_null_in_a_column_rounds_no_other(
    column: Callable[[list, str], Any], dtype: str
) -> None:
    large = LARGE if dtype == "Int64" else 2**63 + 2**20
    ids = [None, 0, large, large + 1, large + 1, None, None, 0, 0]
    expected = [True, True, True, True, False, True, True, True, False]
    assert SessionFlags(column(ids, dtype)).tolist() == expected
    whole = [large, large + 1, large + 1]
    assert SessionFlags(column(whole, dtype)).tolist() == [True, True, False]
    assert SessionFlags(column([], dtype)).tolist() == []


@pytest.mark.parametrize("bars", [1, 60, 150, 400])
@pytest.mark.parametrize("first", [None, 7, LARGE])
def test_every_container_gives_the_same_flags(first: int | None, bars: int) -> None:
    rng = np.random.default_rng(bars)
    kinds = [None, 0, 7, LARGE, LARGE + 1, 2**62, 2**62 + 1]
    ids = [first, *(kinds[k] for k in rng.integers(0, len(kinds), bars - 1))]
    expected = [True] + [
        None in (before, now) or before != now for before, now in zip(ids, ids[1:])
    ]
    for same in (
        ids,
        tuple(ids),
        _objects(*ids),
        pd.Series(_objects(*ids)),
        pd.Series(ids, dtype="Int64"),
        pd.Series(ids, dtype="UInt64"),
        pd.array(ids, dtype="Int64"),
        pl.Series(ids, dtype=pl.Int64),
        pl.Series(ids, dtype=pl.UInt64),
    ):
        assert SessionFlags(same).tolist() == expected
    whole = [0 if one is None else one for one in ids]
    expected = [True] + [before != now for before, now in zip(whole, whole[1:])]
    array = np.array(whole)
    for same in (
        whole,
        array,
        array.astype(">i8"),
        array.astype("u8"),
        np.repeat(array, 2)[::2],
        pd.Series(whole),
        pd.Series(whole, dtype="Int64"),
        pl.Series(whole),
    ):
        assert SessionFlags(same).tolist() == expected


@pytest.mark.parametrize(
    ("ids", "expected"),
    [
        ([LARGE, LARGE + 1, 0.5], [True, False, True]),
        ([LARGE, LARGE + 1, None, 0.5], [True, False, True, True]),
        ([LARGE, LARGE + 1, "7"], [True, False, True]),
        ([LARGE, LARGE + 1, True, 1], [True, True, True, False]),
        ([None, None], [True, True]),
    ],
    ids=str,
)
def test_only_integers_and_missing_ones_are_exact(ids: list, expected: list) -> None:
    for same in (ids, tuple(ids), _objects(*ids)):
        assert SessionFlags(same).tolist() == expected


# The texts are those of taflow 0.1.2.
@pytest.mark.parametrize(
    ("ids", "error", "text"),
    [
        (np.zeros((2, 2)), TypeError, "dimensionality mismatch:\n from=2, to=1"),
        (np.zeros((2, 2), int), TypeError, "dimensionality mismatch:\n from=2, to=1"),
        ([[1, 2], [3, 4]], TypeError, "dimensionality mismatch:\n from=2, to=1"),
        (5, TypeError, "dimensionality mismatch:\n from=0, to=1"),
        (np.arange(6.0)[::2], TypeError, "The given array is not contiguous"),
        (["a"], ValueError, "could not convert string to float: 'a'"),
        ([1, pd.NA], TypeError, "float() argument must be a string or a real number"),
        ([1, pd.NaT], TypeError, "float() argument must be a string or a real number"),
        (_objects(1, pd.NA), TypeError, "float() argument must be a string or"),
        ([10**400], OverflowError, "int too large to convert to float"),
    ],
    ids=str,
)
def test_refused_sessions_say_why(ids: Any, error: type, text: str) -> None:
    with pytest.raises(error) as refused:
        SessionFlags(ids)
    assert text in str(refused.value)


# The line that a warning names, however Python found the package


@pytest.mark.parametrize("found", ["dots", "relative", "compiled"])
def test_each_call_site_has_its_warning(found: str, tmp_path: Path) -> None:
    package = Path(taflow.__file__).parent
    ignored = shutil.ignore_patterns("__pycache__")
    shutil.copytree(package, tmp_path / "site" / "taflow", ignore=ignored)
    if found == "compiled":
        # As a build elsewhere leaves it: only `.pyc` files, with the names from there.
        site = tmp_path / "site"
        compileall.compile_dir(site, quiet=1, legacy=True, ddir="/built/elsewhere")
        for source in site.rglob("*.py"):
            source.unlink()
    entry = {
        "dots": f"{tmp_path}/site/../site",
        "relative": f"../{tmp_path.name}/site",
        "compiled": f"{tmp_path}/site",
    }
    script = tmp_path / "script.py"
    script.write_text(
        "import sys\n"
        f"sys.path.insert(0, {entry[found]!r})\n"
        "import taflow\n"
        "taflow.BarsSince()\n"
        "taflow.BarsSince()\n"
        "print(taflow.__file__)\n"
    )
    run = subprocess.run(
        [sys.executable, "-W", "default", str(script)],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=True,
    )
    assert Path(tmp_path, run.stdout.strip()).resolve().is_relative_to(tmp_path)
    warned = [line for line in run.stderr.splitlines() if "FutureWarning" in line]
    assert [line.split(": FutureWarning")[0] for line in warned] == [
        f"{script}:4",
        f"{script}:5",
    ]


# SessionVolumeLevels in several threads


def _volume_bars(bars: int) -> tuple[np.ndarray, ...]:
    close = 100.0 + np.cumsum(np.random.default_rng(3).normal(0, 0.1, bars))
    return close, close, close, np.ones(bars), np.arange(bars) == 0


def test_other_threads_run_while_volume_is_booked() -> None:
    bars = _volume_bars(60_000)
    levels = taflow.SessionVolumeLevels(bin_size=0.05)
    began = threading.Event()

    def book() -> tuple[float, float]:
        began.set()
        start = time.perf_counter()
        levels.extend(*bars)
        return start, time.perf_counter()

    beats = []
    with ThreadPoolExecutor(1) as pool:
        booked = pool.submit(book)
        began.wait()
        while not booked.done():
            beats.append(time.perf_counter())
            time.sleep(0.0005)
    start, end = booked.result()
    # Were the lock of Python held, this thread would run only before and after.
    quarter = (end - start) / 4
    middle = [beat for beat in beats if start + quarter < beat < end - quarter]
    assert len(middle) >= 3


def test_threads_may_share_the_volume_levels() -> None:
    bars = _volume_bars(5_000)
    levels = taflow.SessionVolumeLevels(bin_size=0.05)

    def use() -> None:
        for _ in range(5):
            levels.extend(*bars)
            levels.append(100.0, 100.0, 100.0, 1.0, True)
            assert levels.value is not None
            assert len(levels) >= 5_001
            assert len({len(column) for column in levels.compute()}) == 1

    _in_threads(use)
    assert len(levels) == 4 * 5 * 5_001
    alone = taflow.SessionVolumeLevels(bin_size=0.05).extend(*bars).compute()
    for column, expected in zip(levels.reset().extend(*bars).compute(), alone):
        assert column.tobytes() == expected.tobytes()


# FractalDimension


def test_a_random_walk_has_a_dimension_near_one_and_a_half() -> None:
    steps = np.random.default_rng(17).normal(0.0, 0.01, 20_000)
    prices = 100.0 * np.exp(np.cumsum(steps))
    means = [
        np.nanmean(
            taflow.FractalDimension(200, rescaled_range_of=of).extend(prices).compute()
        )
        for of in ("returns", "prices")
    ]
    assert means[0] == pytest.approx(1.5, abs=0.06)
    assert means[1] == pytest.approx(1.1, abs=0.06)


@pytest.mark.parametrize("bad", [0.0, -1.0, NAN, np.inf])
def test_a_price_that_is_none_leaves_the_window(bad: float) -> None:
    prices = 100.0 + np.sin(np.arange(30.0))
    prices[10] = bad
    state = taflow.FractalDimension(4, rescaled_range_of="returns").extend(prices)
    # The five prices of a window are the bar itself and the four before it.
    has_none = np.isnan(state.compute())
    assert np.flatnonzero(has_none).tolist() == [0, 1, 2, 3, 10, 11, 12, 13, 14]


# RollSpread


def test_the_first_roll_spread_counts_only_changes_that_happened() -> None:
    prices = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0]
    state = taflow.RollSpread(3)
    for prepare in (lambda: state, state.reset):
        prepare().extend(prices[:4])
        assert state.value is None
        state.append(prices[4]).extend(prices[5:])
        np.testing.assert_allclose(
            state.compute(), [NAN] * 4 + [12.0**0.5] * 2, rtol=1e-12
        )


# Windows that stand still


@pytest.mark.parametrize("period", range(3, 31))
def test_a_still_window_gives_no_rounding_error(period: int) -> None:
    moving = 100.0 + np.sin(np.arange(40.0))
    x = np.concatenate([moving, np.full(40, 100.79)])
    y = np.concatenate([moving[::-1], np.full(40, 50.79)])
    for cls in (
        taflow.HedgeRatio,
        taflow.SpreadZScore,
        taflow.RollingCoefficientOfDetermination,
    ):
        assert cls(period).extend(x, y).value == 0.0
    candles = moving, moving + 1.0, moving - 1.0, moving
    bars = [np.concatenate([part, np.full(40, 100.79)]) for part in candles]
    assert taflow.GarmanKlassYangZhang(period).extend(*bars).value == 0.0
    assert taflow.OrnsteinUhlenbeckHalfLife(period).extend(x).value is None
