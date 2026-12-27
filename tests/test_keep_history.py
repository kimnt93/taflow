"""The limit on stored outputs: ``keep_history=N`` keeps the newest N.

The tests ``test_taf18_r*`` hold the rules of ``tests/api/history_rules/logic.json``.
The classes come from the package itself and their series from the names of their
inputs, so a new class is tested without a change here, and a new class that stores
outputs without the keyword fails. ``LOGIC_CASES`` sets how many random cases run; a
failure names the number of its case.
"""

from __future__ import annotations

import ctypes
import importlib
import inspect
import os
import pickle
import pkgutil
import platform
import subprocess
import sys
import threading
import time
import warnings
from typing import Any, NamedTuple

import numpy as np
import pytest

import taflow
from taflow.op import TAPipeline
from tests.api import golden_series

CASES = int(os.environ.get("LOGIC_CASES", "1200"))
# Outputs that a small history may hold beyond the limit before the oldest leave.
SPARE = 64
SERIES = golden_series.make_series()
PARAMETERS = golden_series.PARAMETERS | {
    "DeflatedSharpeRatio": {"number_of_trials": 9, "annual_sharpe_ratio_variance": 0.5}
}
# Classes that take a missing number for a period would refuse it.
NO_NAN = ("periods", "timestamp", "new_session", "anchor", "condition", "entry", "exit")
# Keywords beside `keep_history`, with the values to test together with it.
CHOICES: dict[str, dict[str, list[Any]]] = {
    "BarsSince": {"before_first": ["nan", "zero"]},
    "BreakOfStructureChangeOfCharacter": {"structure_from": ["swings", "bars"]},
    "CommodityChannelIndex": {},  # The names of the columns of a table.
    "FairValueGap": {"max_zones": [1, 3]},
    "FractalDimension": {"rescaled_range_of": ["returns", "prices"]},
    "HighestSince": {"before_first": ["nan", "start"]},
    "LowestSince": {"before_first": ["nan", "start"]},
    "OrderBlock": {"block": ["candle", "leg"]},
    "ProjectionBands": {"center": ["bands", "mean"]},
    "RollingCalmar": {"basis": ["fraction", "absolute"]},
    "RollingRecoveryFactor": {"basis": ["fraction", "absolute"]},
    "RollingVarianceRatio": {"ratio_of": ["horizons", "series"]},
    "SessionVolumeLevels": {"bin_size": [1.0, None]},
}
# Classes that store no output, and what they have instead.
WITHOUT_HISTORY = {
    "ActiveZoneList": "has no compute(): it holds zones, at most `capacity`",
    "Pipeline": "has no compute(): `append` and `extend` return the outputs and the "
    "graph keeps none; its indicators take the keyword",
}

pytestmark = pytest.mark.filterwarnings("ignore::FutureWarning")


def is_private(module: str) -> bool:
    return module.rpartition(".")[2].startswith("_")


def public_classes() -> list[type]:
    """Return every indicator and every other class that takes bars, from the files."""
    found = set()
    for module in pkgutil.walk_packages(taflow.__path__, "taflow."):
        if is_private(module.name):
            continue
        for name, item in vars(importlib.import_module(module.name)).items():
            if (
                inspect.isclass(item)
                and not name.startswith("_")
                and item.__module__.startswith("taflow.")
                and not is_private(item.__module__)
                and (hasattr(item, "append") or "indicators" in item.__module__)
            ):
                found.add(item)
    return sorted(found, key=lambda cls: (cls.__name__, cls.__module__))


PUBLIC = public_classes()
CLASSES = [
    cls for cls in PUBLIC if "keep_history" in inspect.signature(cls).parameters
]
NAMES = [cls.__name__ for cls in CLASSES]


def build(cls: type, **more: Any) -> Any:
    return cls(**PARAMETERS.get(cls.__name__, {}), **more)


def series_of(cls: type) -> list[np.ndarray]:
    return [SERIES[name] for name in golden_series.series_names(cls)]


def columns(outputs: Any) -> tuple[np.ndarray, ...]:
    return outputs if isinstance(outputs, tuple) else (outputs,)


def tail(outputs: Any, limit: int | None) -> Any:
    """Return the newest rows of what ``compute`` gave."""
    kept = [column if limit is None else column[-limit:] for column in columns(outputs)]
    return tuple(kept) if isinstance(outputs, tuple) else kept[0]


def assert_same(actual: Any, expected: Any, where: str) -> None:
    """Compare two results of ``compute`` by type, shape and bits."""
    assert type(actual) is type(expected), where
    left, right = columns(actual), columns(expected)
    assert len(left) == len(right), where
    for place, (one, other) in enumerate(zip(left, right)):
        at = f"{where}, output {place}"
        assert one.dtype == other.dtype, at
        assert one.shape == other.shape, f"{at}: {one.shape}, expected {other.shape}"
        assert one.tobytes() == other.tobytes(), f"{at}: {one}, expected {other}"


def bits(value: Any) -> Any:
    """Return a value of a state so that ``==`` compares its bits."""
    if isinstance(value, (tuple, list)):
        return type(value)(bits(item) for item in value)
    return value.hex() if isinstance(value, float) else value


def outcome(call: Any, *arguments: Any) -> Any:
    """Return what a call returns, or the type and the text of its error."""
    try:
        return call(*arguments)
    except Exception as error:
        return type(error), str(error)


# --- R7: which classes have the keyword -------------------------------------


def test_taf18_r7_each_class_that_stores_outputs_has_the_keyword() -> None:
    """A class without it gives no output for each bar, or is named with a reason."""
    without = [cls for cls in PUBLIC if cls not in CLASSES]
    assert len(CLASSES) >= 393, "TAF18-R7: classes with the keyword are missing"
    assert set(WITHOUT_HISTORY) <= {cls.__name__ for cls in without}
    for cls in without:
        name = cls.__name__
        if name in WITHOUT_HISTORY:
            assert not hasattr(cls, "compute"), f"TAF18-R7: {name}"
            continue
        assert cls.__module__.startswith("taflow.metrics."), (
            f"TAF18-R7: {name} has append and no keep_history: add the keyword, or a "
            "reason to WITHOUT_HISTORY"
        )
        # A history has as many outputs as there are bars; a metric has one result.
        returned = inspect.signature(cls.compute).return_annotation
        assert "ndarray" not in str(returned), f"TAF18-R7: {name} -> {returned}"


@pytest.mark.parametrize("cls", CLASSES, ids=NAMES)
def test_taf18_r7_the_keyword_is_keyword_only_and_optional(cls: type) -> None:
    parameter = inspect.signature(cls).parameters["keep_history"]
    assert parameter.kind is parameter.KEYWORD_ONLY, f"TAF18-R7: {cls.__name__}"
    assert parameter.default is None, f"TAF18-R7: {cls.__name__}"
    assert list(inspect.signature(cls).parameters)[-1] == "keep_history", (
        f"TAF18-R7: {cls.__name__}: the other parameters stand before it"
    )


def test_taf18_r7_a_metric_gives_one_number_however_many_bars() -> None:
    """The metrics store no output: `compute` gives a number, not a history."""
    given = {"initial_capital": 1000.0, "benchmark_returns": SERIES["benchmark_returns"]}
    tested = set()
    for name in taflow.metrics.__all__:
        cls = getattr(taflow.metrics, name)
        for source in [one for one in dir(cls) if one.startswith("from_")]:
            wanted = inspect.signature(getattr(cls, source)).parameters.values()
            names = [one.name for one in wanted if one.default is one.empty][2:]
            bars = 5.0 + SERIES["returns"] if source == "from_equity" else SERIES["returns"]
            inputs = [given.get(one, np.abs(bars)) for one in names]
            result = outcome(getattr(build(cls), source), bars, *inputs)
            if isinstance(result, cls) and name != "MetricPipeline":
                number = result.compute()
                assert number is None or np.ndim(number) == 0, f"TAF18-R7: {name}"
                tested.add(name)
    missing = set(taflow.metrics.__all__) - tested
    assert missing == {"EffectiveNumberOfBets", "MetricPipeline"}, f"TAF18-R7: {missing}"


# --- R1, R3, R4, R9: random calls against a twin without a limit ------------


class Case(NamedTuple):
    """One class with a limit, and the calls that it and its twin get."""

    cls: type
    limit: int
    steps: list[tuple[str, int]]


def warm_up(cls: type) -> int:
    """Return the number of bars before the first number, for the default."""
    first = columns(build(cls).extend(*series_of(cls)).compute())[0]
    numbers = ~np.isnan(first.reshape(len(first), -1)).all(axis=1)
    return int(np.argmax(numbers)) if numbers.any() else 0


WARM_UPS: dict[type, int] = {}


def draw_case(number: int, cls: type) -> tuple[Case, np.random.Generator]:
    rng = np.random.default_rng(number)
    if cls not in WARM_UPS:
        WARM_UPS[cls] = warm_up(cls)
    steps = []
    for _ in range(int(rng.integers(2, 9))):
        kind = str(rng.choice(["append", "extend", "reset"], p=[0.45, 0.45, 0.1]))
        most = {"append": 40, "extend": int(rng.choice([1, 2, 30, 250])), "reset": 1}
        steps.append((kind, int(rng.integers(0, most[kind] + 1))))
    bars = sum(count for kind, count in steps if kind != "reset")
    warm = WARM_UPS[cls]
    choices = [1, 2, warm - 1, warm, warm + 1, bars - 1, bars, bars + 1]
    choices += [SPARE, int(rng.integers(1, 100)), 10**7, 2**63, 10**30]
    return Case(cls, max(1, int(choices[rng.integers(len(choices))])), steps), rng


def draw_series(cls: type, rng: np.random.Generator) -> list[np.ndarray]:
    """Return the series from a random bar on, at times with missing numbers."""
    start = int(rng.integers(0, 200))
    missing = rng.random() < 0.3
    series = []
    for name in golden_series.series_names(cls):
        values = np.concatenate([SERIES[name]] * 4)[start:].copy()
        if missing and name not in NO_NAN:
            values[rng.random(len(values)) < 0.03] = np.nan
        series.append(values)
    return series


def run_case(number: int, cls: type, **choice: Any) -> None:
    case, rng = draw_case(number, cls)
    limited = build(cls, **choice, keep_history=case.limit)
    twin = build(cls, **choice)
    series = draw_series(case.cls, rng)
    label = f"case {number}, {cls.__name__}({choice}, keep_history={case.limit})"
    bar = fed = 0
    for kind, count in case.steps:
        where = f"{label}: {kind} {count} after {fed} bars"
        if kind == "reset":
            assert limited.reset() is limited, where
            twin.reset()
            fed = 0
        elif kind == "extend":
            chunk = [values[bar : bar + count] for values in series]
            assert limited.extend(*chunk) is limited, where
            twin.extend(*chunk)
        else:
            for row in zip(*(values[bar : bar + count].tolist() for values in series)):
                assert limited.append(*row) is limited, where
                twin.append(*row)
                assert bits(limited.value) == bits(twin.value), where
        if kind != "reset":
            bar += count
            fed += count
        whole = twin.compute()
        assert_same(limited.compute(), tail(whole, case.limit), f"TAF18-R1: {where}")
        assert bits(limited.value) == bits(twin.value), f"TAF18-R1: {where}: value"
        assert len(columns(whole)[0]) == fed, f"TAF18-R4: {where}"
        assert len(limited) == len(twin) == fed, (
            f"TAF18-R9: {where}: len() is {len(limited)}, expected {fed}"
        )


def test_taf18_r1_the_newest_outputs_are_those_of_an_unlimited_object() -> None:
    sma = taflow.SimpleMovingAverage(2, keep_history=2).extend([1.0, 3.0, 5.0, 7.0])
    assert sma.compute().tolist() == [4.0, 6.0], "TAF18-R1: its example"
    for number in range(max(CASES, len(CLASSES))):
        run_case(number, CLASSES[number % len(CLASSES)])


def other_keywords(cls: type) -> set[str]:
    parameters = inspect.signature(cls).parameters.values()
    names = {one.name for one in parameters if one.kind is one.KEYWORD_ONLY}
    return names - {"keep_history"}


def test_taf18_r1_beside_every_other_keyword() -> None:
    """The definitions that a keyword chooses, the new ones and those of today."""
    tested = [cls for cls in CLASSES if other_keywords(cls)]
    assert {cls.__name__ for cls in tested} == set(CHOICES), "add its values to CHOICES"
    for cls in tested:
        choices = CHOICES[cls.__name__]
        assert not choices or set(choices) == other_keywords(cls), cls.__name__
        for keyword, values in choices.items():
            for value in values:
                for number in range(max(CASES // 100, 30)):
                    run_case(number, cls, **{keyword: value})


def test_taf18_r3_reset_keeps_the_limit_and_starts_the_count_again() -> None:
    for number in range(max(CASES // 4, len(CLASSES))):
        cls = CLASSES[number % len(CLASSES)]
        rng = np.random.default_rng(number)
        limit = int(rng.integers(1, 90))
        series = draw_series(cls, rng)
        used, fresh = (build(cls, keep_history=limit) for _ in range(2))
        before = int(rng.integers(1, 300))
        used.extend(*[values[:before] for values in series])
        where = f"TAF18-R3: case {number}, {cls.__name__}(keep_history={limit})"
        used.reset()
        assert len(used) == 0, where
        assert all(len(column) == 0 for column in columns(used.compute())), where
        bars = int(rng.integers(limit, limit + 200))
        for state in (used, fresh):
            state.extend(*[values[300 : 300 + bars] for values in series])
        assert_same(used.compute(), fresh.compute(), where)
        assert len(columns(used.compute())[0]) == limit, where
        assert len(used) == bars, where


def test_taf18_r9_len_counts_all_bars() -> None:
    for cls in CLASSES:
        series = series_of(cls)
        state = build(cls, keep_history=3).extend(*[one[:500] for one in series])
        for row in zip(*(one[500:570].tolist() for one in series)):
            state.append(*row)
        assert len(state) == 570, f"TAF18-R9: {cls.__name__}: {len(state)}"
        assert len(columns(state.compute())[0]) == 3, f"TAF18-R9: {cls.__name__}"


def test_taf18_r4_without_the_keyword_all_outputs_stay() -> None:
    """None is no limit, and no limit is what the class does without the keyword."""
    for cls in CLASSES:
        series = series_of(cls)
        plain, none = build(cls), build(cls, keep_history=None)
        for state in (plain, none):
            state.extend(*[one[:300] for one in series])
            for row in zip(*(one[300:400].tolist() for one in series)):
                state.append(*row)
            state.extend(*[one[400:] for one in series])
        whole = build(cls).extend(*series).compute()
        assert len(columns(whole)[0]) == golden_series.BARS, f"TAF18-R4: {cls.__name__}"
        assert_same(plain.compute(), whole, f"TAF18-R4: {cls.__name__}")
        assert_same(none.compute(), whole, f"TAF18-R4: {cls.__name__}")


# --- R2: the numbers that are allowed ---------------------------------------


class Index:
    """A whole number that is no int, as those of other libraries."""

    def __index__(self) -> int:
        return 2


ALLOWED = [1, 2, 2**63, 2**64 - 1, 2**64, 10**30, np.int8(2), np.uint64(2**64 - 1)]
ALLOWED += [np.array(2), Index()]
REFUSED = [0, -1, -(2**70), True, False, np.True_, np.int64(0), np.int32(-5), 2.0]
REFUSED += [0.5, float("nan"), np.float64(2.0), "2", b"2", [2], np.array([2]), object()]
REFUSED += ["9" * 200]


@pytest.mark.parametrize("cls", CLASSES, ids=NAMES)
def test_taf18_r2_a_whole_number_from_one_up(cls: type) -> None:
    prefix = "keep_history must be None or a whole number of at least 1, not "
    for limit in REFUSED:
        with pytest.raises(ValueError) as error:
            build(cls, keep_history=limit)
        assert str(error.value) == prefix + repr(limit)[:80], f"TAF18-R2: {cls}"
    series = [one[:4] for one in series_of(cls)]
    whole = build(cls).extend(*series).compute()
    for limit in ALLOWED:
        kept = build(cls, keep_history=limit).extend(*series).compute()
        most = min(4, int(limit.__index__()))
        assert_same(kept, tail(whole, most), f"TAF18-R2: {cls.__name__}, {limit!r}")


# --- R10: a refused call ----------------------------------------------------


def test_taf18_r10_a_refused_call_leaves_the_outputs() -> None:
    for number in range(max(CASES // 4, len(CLASSES))):
        cls = CLASSES[number % len(CLASSES)]
        rng = np.random.default_rng(number)
        limit = int(rng.integers(1, 90))
        series = draw_series(cls, rng)
        limited, twin = build(cls, keep_history=limit), build(cls)
        fed = int(rng.integers(0, 200))
        bad_calls = [
            ("extend", [one[:50] for one in series[:-1]] + [series[-1][:49]]),
            ("extend", [one[:50] for one in series[:-1]] + [object()]),
            ("extend", [one[:50] for one in series] * 2),
            ("append", [object()] * len(series)),
            ("append", []),
        ]
        for state in (limited, twin):
            state.extend(*[one[:fed] for one in series])
        where = f"TAF18-R10: case {number}, {cls.__name__}(keep_history={limit})"
        refused = 0
        for method, arguments in bad_calls[1 if len(series) == 1 else 0 :]:
            answers = []
            for state in (limited, twin):
                answer = outcome(getattr(state, method), *arguments)
                answers.append("taken" if answer is state else answer)
            assert answers[0] == answers[1], where
            # Some classes take any object as a condition.
            refused += answers[0] != "taken"
            fed += answers[0] == "taken"
            assert len(limited) == len(twin) == fed, where
            assert_same(limited.compute(), tail(twin.compute(), limit), where)
            assert bits(limited.value) == bits(twin.value), where
        assert refused >= 3, where


# --- R5, R6, R8: memory -----------------------------------------------------


class _Heap(ctypes.Structure):
    """``struct mallinfo2`` of the GNU C library."""

    _fields_ = [
        (name, ctypes.c_size_t)
        for name in "arena ordblks smblks hblks hblkhd usmblks fsmblks uordblks "
        "fordblks keepcost".split()
    ]


def heap_reader() -> Any:
    """Return a function that gives the bytes in use of the C heap, or None.

    Rust and numpy take their memory there, the objects of Python do not.
    """
    if platform.libc_ver()[0] != "glibc":
        return None
    try:
        read = ctypes.CDLL(None).mallinfo2
    except AttributeError:  # Older than 2.33.
        return None
    read.restype = _Heap

    def used() -> int:
        heap = read()
        return heap.uordblks + heap.hblkhd

    return used


heap_used = heap_reader()
needs_heap = pytest.mark.skipif(
    heap_used is None, reason="only glibc 2.33 and newer says how much of its heap is used"
)
# What small blocks that wait for their next use may add.
NOISE = 6_000


def heap_after(cls: type, limit: int | None, feed: Any) -> tuple[int, Any]:
    """Return what a fed object holds of the heap, and the object."""
    before = heap_used()
    state = build(cls, keep_history=limit)
    feed(state)
    return heap_used() - before, state


def assert_bounded(cls: type, limit: int, feed: Any, rule: str) -> None:
    """The object with a limit lacks what its twin holds beyond the bound.

    Everything else that they hold is the same, such as windows and zones.
    """
    heap_after(cls, limit, feed)  # What the first use of a class sets up.
    whole, twin = heap_after(cls, None, feed)
    outputs = columns(twin.compute())
    bars = len(outputs[0])
    row = sum(output.nbytes for output in outputs) // bars
    del twin, outputs
    held, state = heap_after(cls, limit, feed)
    assert len(state) == bars
    # A row of several numbers is one column: the spare is in numbers.
    most = (limit + max(limit, SPARE)) * row + NOISE
    assert whole - held >= bars * row - most, (
        f"{rule}: {cls.__name__}(keep_history={limit}) holds {held} bytes after {bars} "
        f"bars, without a limit {whole}: more than {most} bytes of outputs"
    )


def long_series(cls: type, bars: int) -> list[np.ndarray]:
    times = bars // golden_series.BARS + 1
    return [np.concatenate([one] * times)[:bars] for one in series_of(cls)]


@needs_heap
def test_taf18_r5_the_buffer_is_bounded_by_the_limit() -> None:
    """Bar by bar and in chunks, for every class."""
    for cls in CLASSES:
        series = long_series(cls, 3_000)
        rows = list(zip(*(one[:1_500].tolist() for one in series)))

        def feed(state: Any) -> None:
            for row in rows:
                state.append(*row)
            for start in range(1_500, 3_000, 30):
                state.extend(*[one[start : start + 30] for one in series])

        for limit in (1, 100):
            assert_bounded(cls, limit, feed, "TAF18-R5")


@needs_heap
def test_taf18_r5_bar_by_bar_holds_no_more_than_in_one_call() -> None:
    """A buffer that doubles must stop at the bound, here 2,200 and not 4,096 rows."""
    for cls in CLASSES:
        series = long_series(cls, 2_300)
        rows = list(zip(*(one.tolist() for one in series)))

        def bar_by_bar(state: Any) -> None:
            for row in rows:
                state.append(*row)

        for feed in (bar_by_bar, lambda state: state.extend(*series)):
            heap_after(cls, 1_100, feed)
        slow, _ = heap_after(cls, 1_100, bar_by_bar)
        fast, _ = heap_after(cls, 1_100, lambda state: state.extend(*series))
        assert slow <= fast + NOISE, f"TAF18-R5: {cls.__name__}: {slow}, {fast} bytes"


@needs_heap
def test_taf18_r6_a_long_backfill_gives_its_memory_back() -> None:
    for cls in CLASSES:
        series = long_series(cls, 4_000)

        def feed(state: Any) -> None:
            state.append(*(one[0].item() for one in series))
            state.extend(*series)

        assert_bounded(cls, 100, feed, "TAF18-R6")


@needs_heap
def test_taf18_r8_a_large_limit_takes_no_memory_in_advance() -> None:
    for cls in CLASSES:
        series = [one[:8] for one in series_of(cls)]

        def feed(state: Any) -> None:
            for row in zip(*(one.tolist() for one in series)):
                state.append(*row)
            state.extend(*series)

        heap_after(cls, 5, feed)
        small, _ = heap_after(cls, 5, feed)
        for limit in (None, 10**7, 2**63, 10**30):
            held, _ = heap_after(cls, limit, feed)
            assert held <= small + NOISE, f"TAF18-R8: {cls.__name__}: {held}, {small}"


RESIDENT = """
import sys
import numpy as np
import taflow

def resident():
    with open("/proc/self/statm") as file:
        return int(file.read().split()[1]) * {page}

name, limit = sys.argv[1], None if sys.argv[2] == "None" else int(sys.argv[2])
bars = np.linspace(90.0, 110.0, 5_000)
inputs = {{
    "SimpleMovingAverage": [bars],
    "BollingerBands": [bars],
    "CandleDoji": [bars, bars + 1.0, bars - 1.0, bars],
    "VolumeByTimeProfile": [bars] * 5 + [np.arange(5_000) * 60_000_000_000],
}}[name]
state = getattr(taflow, name)(keep_history=limit)
rows = list(zip(*(one[:500].tolist() for one in inputs)))
def feed(rounds):
    for _ in range(rounds):
        state.extend(*inputs)
        for row in rows:
            state.append(*row)
        state.compute() if limit else None
feed(5)
before = resident()
feed(int(sys.argv[3]))
print(resident() - before)
"""


@pytest.mark.skipif(not sys.platform.startswith("linux"), reason="reads /proc")
@pytest.mark.parametrize(
    ("name", "rounds"),
    [
        ("SimpleMovingAverage", 400),
        ("BollingerBands", 150),
        ("CandleDoji", 800),
        ("VolumeByTimeProfile", 25),
    ],
)
def test_taf18_r5_a_long_feed_keeps_the_process_small(name: str, rounds: int) -> None:
    """Without the limit the same feed grows, so the test can see a growth."""
    code = RESIDENT.format(page=os.sysconf("SC_PAGE_SIZE"))
    grown = {}
    for limit in ("100", "None"):
        words = [sys.executable, "-c", code, name, limit, str(rounds)]
        done = subprocess.run(words, capture_output=True, text=True, timeout=120)
        assert done.returncode == 0, done.stderr
        grown[limit] = int(done.stdout)
    assert grown["None"] > 10_000_000, f"the control did not grow: {grown}"
    assert grown["100"] < 2_000_000, f"TAF18-R5: {name} grew: {grown}"


def test_taf18_r11_a_bar_costs_the_same_for_every_limit() -> None:
    """A history that moved its N outputs on each bar would take 100 times as long."""
    prices = np.linspace(90.0, 110.0, 250_000)
    rows = prices[:60_000].tolist()

    def seconds(limit: int | None) -> float:
        best = float("inf")
        for _ in range(3):
            state = taflow.SimpleMovingAverage(5, keep_history=limit).extend(prices)
            start = time.perf_counter()
            for price in rows:
                state.append(price)
            best = min(best, time.perf_counter() - start)
        return best

    plain = seconds(None)
    for limit in (1, 100, 100_000):
        taken = seconds(limit)
        assert taken < 8 * plain, f"TAF18-R11: N={limit}: {taken} s, without {plain} s"


# --- Beside other features --------------------------------------------------


def test_a_pipeline_takes_indicators_with_a_limit() -> None:
    def run(limit: int | None) -> tuple[list[dict], Any]:
        pipe = TAPipeline()
        close = pipe.source("close")
        bands = taflow.BollingerBands(period=5, keep_history=limit)
        node = pipe.indicator("bands", bands, close)
        mean = taflow.SimpleMovingAverage(3, keep_history=limit)
        pipe.output("upper", node[0])
        pipe.output("mean", pipe.indicator("mean", mean, node[1], skip_nan=True))
        history = pipe.extend({"close": SERIES["close"][:200]})
        rows = [pipe.append({"close": one}) for one in SERIES["close"][200:].tolist()]
        return [{key: one.tolist() for key, one in history.items()}, *rows], bands

    limited, bands = run(7)
    plain, whole = run(None)
    np.testing.assert_equal(limited, plain)
    assert_same(bands.compute(), tail(whole.compute(), 7), "pipeline")


def warnings_of(cls: type, **keywords: Any) -> list[tuple[str, str]]:
    """Return the text and the file of each warning that the constructor gives."""
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        cls(**keywords)
    return [(str(one.message), one.filename) for one in caught]


def test_a_warning_points_at_the_line_of_the_caller() -> None:
    """The keyword changes no warning, and a choice silences it beside the keyword."""
    warned = set()
    for cls in CLASSES:
        plain = warnings_of(cls)
        limited = warnings_of(cls, keep_history=5)
        assert limited == plain, cls.__name__
        assert all(file == __file__ for _, file in limited), cls.__name__
        warned |= {cls.__name__} if limited else set()
        for keyword, values in CHOICES.get(cls.__name__, {}).items():
            for value in values:
                chosen = warnings_of(cls, **{keyword: value}, keep_history=5)
                assert chosen == [], f"{cls.__name__}({keyword}={value!r})"
    assert warned == set(CHOICES) - {"CommodityChannelIndex", "FairValueGap"}


def test_a_subclass_with_the_arguments_of_before() -> None:
    class Old(taflow.SimpleMovingAverage):
        def __init__(self, period: int) -> None:
            super().__init__(period)

    class New(taflow.MathSin):
        def __init__(self) -> None:
            super().__init__(keep_history=2)

    assert len(Old(2).extend(SERIES["close"]).compute()) == golden_series.BARS
    assert len(New().extend(SERIES["close"]).compute()) == 2
    with pytest.raises(TypeError):
        taflow.SimpleMovingAverage(2, 5)
    with pytest.raises(TypeError):
        pickle.dumps(taflow.SimpleMovingAverage(2, keep_history=5))


@pytest.mark.parametrize("limit", [None, 1, 100])
@pytest.mark.parametrize("name", ["SimpleMovingAverage", "SessionVolumeLevels"])
def test_threads_share_an_object(name: str, limit: int | None) -> None:
    """Four threads append while one reads: no bar is lost and no call fails."""
    cls = getattr(taflow, name)
    state = build(cls, keep_history=limit)
    rows = list(zip(*(one[:300].tolist() for one in series_of(cls))))
    failures: list[BaseException] = []

    def work(call: Any) -> None:
        try:
            for _ in range(10):
                call()
        except BaseException as error:
            failures.append(error)

    def read() -> None:
        for _ in range(100):
            assert len({len(column) for column in columns(state.compute())}) == 1

    def feed() -> None:
        for row in rows:
            state.append(*row)

    threads = [threading.Thread(target=work, args=(feed,)) for _ in range(4)]
    threads.append(threading.Thread(target=work, args=(read,)))
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert not failures
    assert len(state) == 4 * 10 * len(rows)
    assert len(columns(state.compute())[0]) == min(len(state), limit or len(state))
