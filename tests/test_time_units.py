"""A timestamp that carries a unit means the same instant in every unit.

The tests ``test_taf21_r*`` hold the rules of ``tests/api/time_unit_rules/logic.json``.
The classes come from the package itself: a new one with an input ``timestamp`` is
tested without a change here, but for its place in ``expected_outputs``. What a unit
means is written here on its own, in whole numbers of Python. ``LOGIC_CASES`` sets how
many random cases run; a failure names its case, with fewer bars where that fails too.
"""

from __future__ import annotations

import functools
import inspect
import os
import pathlib
import random
import re
import subprocess
import sys
from collections import deque
from datetime import date, datetime, timedelta, timezone
from fractions import Fraction
from typing import Any, Callable, NamedTuple

import numpy as np
import pandas as pd
import polars as pl
import pyarrow as pa
import pytest
from pyarrow.compute import run_end_encode

import taflow
from taflow.op import AdaptInput, SessionFlags, TAExpr, TAPipeline

ROOT = pathlib.Path(__file__).resolve().parent.parent
CASES = int(os.environ.get("LOGIC_CASES", "1500"))
FIELDS = ("open", "high", "low", "close", "volume", "timestamp")
LAST = 2**63 - 1
NO_TIME = -(2**63)  # The count of NaT.
DAY = 86_400 * 10**9
MINUTE = 60 * 10**9


def classes_with(parameter: str) -> list[str]:
    """Return the public classes whose `append` or `extend` takes this input."""
    found = []
    for name in taflow.indicators.__all__:
        cls = getattr(taflow.indicators, name)
        methods = [getattr(cls, way, None) for way in ("append", "extend")]
        if any(m and parameter in inspect.signature(m).parameters for m in methods):
            found.append(name)
    return found


NAMES = classes_with("timestamp")


# --- What a unit means -------------------------------------------------------

NANOSECONDS = {
    "W": 7 * DAY,
    "D": DAY,
    "h": 60 * MINUTE,
    "m": MINUTE,
    "s": 10**9,
    "ms": 10**6,
    "us": 1000,
    "ns": 1,
    "ps": Fraction(1, 10**3),
    "fs": Fraction(1, 10**6),
    "as": Fraction(1, 10**9),
}


@functools.lru_cache(maxsize=None)
def split(unit: str) -> tuple[int, str]:
    many, name = re.fullmatch(r"(\d*)(\w+)", unit).groups()
    return int(many or 1), name


def instant(count: int, unit: str) -> Fraction:
    """Return the nanoseconds since 1970 of a count of `datetime64[unit]`."""
    many, name = split(unit)
    if name not in ("Y", "M"):
        return Fraction(count * many * NANOSECONDS[name])
    months = count * many * (12 if name == "Y" else 1)
    first = date(1970 + months // 12, months % 12 + 1, 1)
    return Fraction((first - date(1970, 1, 1)).days * DAY)


@functools.lru_cache(maxsize=None)
def limits(unit: str) -> tuple[int, int]:
    """Return the lowest and the highest count that is a time in 64 bits."""
    many, name = split(unit)
    if name in ("Y", "M"):
        months = many * (12 if name == "Y" else 1)
        # October 1677 to April 2262 are the first and the last month that begin there.
        return -((292 * 12 + 3) // months), (292 * 12 + 3) // months
    size = many * NANOSECONDS[name]
    highest = min(LAST, int(LAST / Fraction(size)))
    return -highest, highest


# --- The forms in which a caller has times ------------------------------------


def m8(counts: list[int], unit: str) -> np.ndarray:
    return np.array(counts, dtype=np.int64).view(f"M8[{unit}]")


def arrow(counts: list[int], unit: str, zone: str | None = None) -> pa.Array:
    return pa.array(counts, pa.int64()).cast(pa.timestamp(unit, zone))


def arrow_dtype(array: pa.Array) -> pd.Series:
    return pd.Series(pd.array(array, dtype=pd.ArrowDtype(array.type)))


class Marked(pa.ExtensionType):
    """A type of a user that stores a time."""

    def __init__(self, storage: pa.DataType) -> None:
        super().__init__(storage, "taflow.test.marked")

    def __arrow_ext_serialize__(self) -> bytes:
        return b""

    @classmethod
    def __arrow_ext_deserialize__(cls, storage: pa.DataType, _: bytes) -> "Marked":
        return cls(storage)


def marked(array: pa.Array) -> pa.Array:
    return pa.ExtensionArray.from_storage(Marked(array.type), array)


def date32(counts: list[int]) -> pa.Array:
    return pa.array(counts, pa.int32()).cast(pa.date32())


def in_chunks(array: pa.Array) -> pa.ChunkedArray:
    """Return two chunks, each with a dictionary of its own if the type has one."""
    half = len(array) // 2
    parts = [array[:half], array[half:]]
    if pa.types.is_dictionary(array.type):
        parts = [part.dictionary_decode().dictionary_encode() for part in parts]
    return pa.chunked_array(parts, type=array.type)


def in_zone(series: pd.Series) -> pd.Series:
    return series.dt.tz_localize("UTC").dt.tz_convert("Asia/Kathmandu")


def datetimes(counts: list[int], unit: str) -> list[datetime]:
    micros = [int(instant(one, unit)) // 1000 for one in counts]
    return [datetime(1970, 1, 1) + timedelta(microseconds=one) for one in micros]


def with_offsets(times: list[datetime]) -> list[datetime]:
    """Say the same instants on the clocks of several places."""
    utc = [one.replace(tzinfo=timezone.utc) for one in times]
    zones = [timezone(timedelta(minutes=m)) for m in (-300, 0, 345, 839)]
    return [one.astimezone(zones[at % 4]) for at, one in enumerate(utc)]


def strided(counts: list[int], unit: str) -> np.ndarray:
    return np.repeat(m8(counts, unit), 2)[::2]


def misaligned(counts: list[int], unit: str) -> np.ndarray:
    table = np.zeros(len(counts), dtype=[("flag", "i1"), ("time", f"M8[{unit}]")])
    table["time"] = m8(counts, unit)
    return table["time"]


def polars(counts: list[int], unit: str, zone: str | None = None) -> pl.Series:
    return pl.Series("time", counts, dtype=pl.Int64).cast(pl.Datetime(unit, zone))


def objects(values: list) -> np.ndarray:
    array = np.empty(len(values), dtype=object)
    array[:] = values
    return array


NUMPY = ("Y", "M", "W", "D", "h", "m", "s", "ms", "us", "ns", "ps", "fs", "as")
MULTIPLES = ("3M", "2D", "90m", "25s", "7ms", "100us", "250ns", "1500ps", "4fs")
LIBRARY = ("s", "ms", "us", "ns")


class Form(NamedTuple):
    units: tuple[str, ...]
    make: Callable[[list[int], str], Any]
    # Which values `append` gets; without it those of numpy.
    scalars: Callable[[Any], list] | None = None


FORMS = {
    "numpy": Form(NUMPY + MULTIPLES, m8),
    "numpy big-endian": Form(
        LIBRARY, lambda c, u: m8(c, u).astype(np.dtype(f"M8[{u}]").newbyteorder(">"))
    ),
    "numpy strided": Form(("us",), strided),
    "numpy misaligned": Form(("ms",), misaligned),
    "numpy timedelta64": Form(
        NUMPY[2:], lambda c, u: np.array(c, dtype=np.int64).view(f"m8[{u}]"), list
    ),
    "list of datetime64": Form(NUMPY + MULTIPLES, lambda c, u: list(m8(c, u))),
    "objects of datetime64": Form(LIBRARY, lambda c, u: objects(list(m8(c, u)))),
    "pandas": Form(LIBRARY, lambda c, u: pd.Series(m8(c, u)), list),
    "pandas index": Form(LIBRARY, lambda c, u: pd.DatetimeIndex(m8(c, u)), list),
    "pandas frame": Form(LIBRARY, lambda c, u: pd.DataFrame({"time": m8(c, u)})),
    "pandas zone": Form(LIBRARY, lambda c, u: in_zone(pd.Series(m8(c, u))), list),
    "pandas sparse": Form(
        LIBRARY, lambda c, u: pd.Series(pd.arrays.SparseArray(m8(c, u)))
    ),
    "pandas UTC": Form(
        LIBRARY, lambda c, u: pd.Series(m8(c, u)).dt.tz_localize("UTC"), list
    ),
    "pandas category": Form(
        LIBRARY, lambda c, u: pd.Series(m8(c, u)).astype("category")
    ),
    "list of Timestamp": Form(LIBRARY, lambda c, u: list(pd.Series(m8(c, u))), list),
    "pandas of Arrow": Form(LIBRARY, lambda c, u: arrow_dtype(arrow(c, u))),
    "pandas of Arrow, zone": Form(
        LIBRARY, lambda c, u: arrow_dtype(arrow(c, u, "America/New_York"))
    ),
    "pandas of Arrow date32": Form(
        ("D",),
        lambda c, u: arrow_dtype(pa.array(c, pa.int32()).cast(pa.date32())),
        list,
    ),
    "polars": Form(LIBRARY[1:], polars),
    "polars zone": Form(LIBRARY[1:], lambda c, u: polars(c, u, "Asia/Tokyo")),
    "polars frame": Form(LIBRARY[1:], lambda c, u: pl.DataFrame([polars(c, u)])),
    "polars Date": Form(
        ("D",), lambda c, u: pl.Series(c, dtype=pl.Int32).cast(pl.Date), list
    ),
    "arrow": Form(LIBRARY, arrow),
    "arrow zone": Form(LIBRARY, lambda c, u: arrow(c, u, "America/New_York")),
    "arrow chunks": Form(
        LIBRARY,
        lambda c, u: pa.chunked_array(
            [arrow(c[: len(c) // 2], u), arrow(c[len(c) // 2 :], u)]
        ),
    ),
    "arrow date32": Form(
        ("D",), lambda c, u: pa.array(c, pa.int32()).cast(pa.date32())
    ),
    "arrow date64": Form(
        ("D",),
        lambda c, u: pa.array([one * 86_400_000 for one in c], pa.int64()).cast(
            pa.date64()
        ),
    ),
    "arrow dictionary": Form(LIBRARY, lambda c, u: arrow(c, u).dictionary_encode()),
    "arrow dictionary chunks": Form(
        LIBRARY, lambda c, u: in_chunks(arrow(c, u).dictionary_encode())
    ),
    "arrow dictionary zone": Form(
        LIBRARY, lambda c, u: arrow(c, u, "America/New_York").dictionary_encode()
    ),
    "arrow dictionary date32": Form(
        ("D",), lambda c, u: date32(c).dictionary_encode()
    ),
    "arrow duration": Form(
        LIBRARY, lambda c, u: pa.array(c, pa.int64()).cast(pa.duration(u))
    ),
    "arrow extension": Form(LIBRARY, lambda c, u: marked(arrow(c, u))),
    "pandas of Arrow, dictionary": Form(
        LIBRARY, lambda c, u: arrow_dtype(arrow(c, u, "UTC").dictionary_encode())
    ),
    "list of datetime": Form(("s", "ms", "us"), datetimes, list),
    "list of datetime, zones": Form(
        ("s", "ms", "us"), lambda c, u: with_offsets(datetimes(c, u)), list
    ),
    "list of date": Form(
        ("D",), lambda c, u: [one.date() for one in datetimes(c, u)], list
    ),
}
try:
    np.asarray(run_end_encode(arrow([0], "us")))
except pa.ArrowNotImplementedError:  # Old versions refuse to give their values.
    pass
else:
    FORMS["arrow runs"] = Form(LIBRARY, lambda c, u: run_end_encode(arrow(c, u)))
    FORMS["arrow runs, zone"] = Form(
        LIBRARY, lambda c, u: run_end_encode(arrow(c, u, "America/New_York"))
    )
PAIRS = [(form, unit) for form, one in FORMS.items() for unit in one.units]


def column_and_scalars(form: str, counts: list[int], unit: str) -> tuple[Any, list]:
    column = FORMS[form].make(counts, unit)
    scalars = FORMS[form].scalars
    return column, scalars(column) if scalars else list(m8(counts, unit))


# --- Random bars --------------------------------------------------------------


class Case(NamedTuple):
    name: str
    form: str
    unit: str
    offset: int
    counts: list[int]
    prices: list[list[float]]
    cuts: list[tuple[int, str]]  # Where each part ends, and the way that feeds it.


def draw_counts(rng: random.Random, unit: str, offset: int, bars: int) -> list[int]:
    """Draw times on a midnight of the place, one count beside it, and in between."""
    low, high = limits(unit)
    if split(unit)[1] in ("Y", "M"):
        near = rng.randint(low, high)
        return [max(low, min(high, near + rng.randint(-1, 2))) for _ in range(bars)]
    size = split(unit)[0] * NANOSECONDS[split(unit)[1]]
    parts = Fraction(size).denominator  # This many counts are whole nanoseconds.
    # From the end of the range to the bars around 1970.
    reach = min(LAST, int(high * size))
    reach = min(reach, rng.choice((LAST, LAST, 20_000 * DAY, 3 * DAY, 10**10)))
    near, counts = rng.randint(-reach, reach), []
    for _ in range(bars):
        near += rng.choice((0, 0, 1, 1, 2, -1)) * min(DAY, reach)
        midnight = near // DAY * DAY - offset * MINUTE
        inside = rng.randrange(min(DAY, reach + 1))
        time = midnight + rng.choice((0, 0, inside, 6 * 60 * MINUTE))
        if reach < DAY and time != 0:
            time = rng.randint(-reach, reach)
        count = time * parts // int(size * parts) + rng.choice((0, 0, parts, -parts))
        count = max(low + parts, min(high, count))
        counts.append(count - count % parts)
    return counts


def draw_prices(rng: random.Random, bars: int) -> list[list[float]]:
    prices = []
    for _ in range(bars):
        low, high = sorted(round(rng.uniform(90, 110), 2) for _ in range(2))
        inside = [round(rng.uniform(low, high), 2) for _ in range(2)]
        prices.append([inside[0], high, low, inside[1], float(rng.randint(1, 9))])
    return prices


def draw(rng: random.Random, number: int, names: list[str] = NAMES) -> Case:
    # The first cases go through each class and each form in each unit.
    form, unit = PAIRS[number % len(PAIRS)]
    name = names[(number + number // len(PAIRS)) % len(names)]
    offset = rng.choice((0, 0, 60, -300, 330, 345, 839, -720))
    bars = rng.randint(1, 9)
    ends = sorted({bars, *(rng.randint(0, bars) for _ in range(rng.randint(0, 3)))})
    cuts = [(end, rng.choice(("extend", "extend", "append"))) for end in ends]
    counts = draw_counts(rng, unit, offset, bars)
    return Case(name, form, unit, offset, counts, draw_prices(rng, bars), cuts)


def fewer_bars(case: Case) -> Any:
    for at in range(len(case.counts)):
        if len(case.counts) > 1:
            yield case._replace(
                counts=case.counts[:at] + case.counts[at + 1 :],
                prices=case.prices[:at] + case.prices[at + 1 :],
                cuts=[(end - (end > at), way) for end, way in case.cuts],
            )


def every_case(rule: str, holds: Callable[[Case], None], names: Any = NAMES) -> None:
    """Try LOGIC_CASES cases, and report one that fails with as few bars as it needs."""

    def fault(case: Case) -> Exception | None:
        try:
            holds(case)
        except Exception as error:
            return error
        return None

    for number in range(max(CASES, len(PAIRS))):
        case = draw(random.Random(number), number, names)
        if not (error := fault(case)):
            continue
        while less := next(filter(fault, fewer_bars(case)), None):
            case, error = less, fault(less)
        text = " ".join(f"{type(error).__name__}: {error}".split())[:600]
        raise AssertionError(f"{rule}: {text}; {case}") from error


def outputs(state: Any) -> list[np.ndarray]:
    result = state.compute()
    return list(result) if isinstance(result, tuple) else [result]


def seen(state: Any) -> tuple:
    """Return all that a caller sees of a state, so that == compares its bits."""
    return len(state), repr(state.value), [one.tobytes() for one in outputs(state)]


def build(name: str, offset: int) -> Any:
    return getattr(taflow, name)(utc_offset_minutes=offset)


def nanoseconds(case: Case) -> list[int]:
    return [int(instant(one, case.unit)) for one in case.counts]


def from_integers(case: Case) -> tuple:
    state = build(case.name, case.offset)
    times = np.array(nanoseconds(case), dtype=np.int64)
    return seen(state.extend(*np.array(case.prices).T, times))


# --- The classes, against a calculation of its own ----------------------------


def expected_outputs(
    name: str, offset: int, prices: list[list[float]], times: list[int]
) -> list[list]:
    """Calculate the outputs of a class with the integers of Python."""
    locals_ = [time + offset * MINUTE for time in times]
    days = [local // DAY for local in locals_]
    hours = [local % DAY // (60 * MINUTE) for local in locals_]
    nothing = float("nan")
    result = []
    for now, bar in enumerate(prices):
        # The bars since the last midnight that came between two of them.
        start = now
        while start and days[start - 1] == days[now]:
            start -= 1
        session = prices[start : now + 1]
        returns = [
            (at, prices[at][3] / prices[at - 1][3] - 1.0) for at in range(1, now + 1)
        ]
        if name == "SessionVolumeWeightedAveragePrice":
            total = sum(sum(one[1:4]) / 3.0 * one[4] for one in session)
            result.append(total / sum(one[4] for one in session))
        elif name == "AverageDailyRange":
            ranges, first = [], 0
            for at in range(1, now + 1):
                if days[at] != days[at - 1]:
                    done = prices[first:at]
                    ranges.append(max(o[1] for o in done) - min(o[2] for o in done))
                    first = at
            last = ranges[-14:]
            result.append(sum(last) / len(last) if last else nothing)
        elif name in ("OvernightGap", "OvernightIntradayReturn"):
            gap = prices[start][0] / prices[start - 1][3] - 1.0 if start else nothing
            intraday = bar[3] / prices[start][0] - 1.0 if start else nothing
            result.append(gap if name == "OvernightGap" else [gap, intraday])
        elif name == "SessionRange":
            row = []
            for third in range(3):
                bars = [
                    prices[at]
                    for at in range(start, now + 1)
                    if hours[at] // 8 == third
                ]
                row.append(
                    max(o[1] for o in bars) - min(o[2] for o in bars) if bars else 0.0
                )
            result.append(row)
        else:
            by_day = name == "DayOfWeekReturnProfile"
            place = [(day + 3) % 7 for day in days] if by_day else hours
            row = []
            for bucket in range(7 if by_day else 24):
                values = returns
                if name == "VolumeByTimeProfile":
                    values = [(at, prices[at][4]) for at in range(now + 1)]
                found = [value for at, value in values if place[at] == bucket]
                if name == "IntradayVolatilityProfile":
                    row.append(float(np.std(found, ddof=1)) if len(found) > 1 else 0.0)
                else:
                    row.append(sum(found) / len(found) if found else 0.0)
            is_ready = name == "VolumeByTimeProfile" or now
            result.append(row if is_ready else [nothing] * len(row))
    return result


def as_calculated(name: str, offset: int, prices: list, times: list[int]) -> None:
    state = build(name, offset)
    state.extend(*np.array(prices).T, np.array(times, dtype=np.int64))
    found = outputs(state)
    found = np.stack(found, axis=1) if len(found) > 1 else found[0]
    expected = np.array(expected_outputs(name, offset, prices, times))
    np.testing.assert_allclose(found, expected, rtol=1e-9, atol=1e-11)


def test_the_classes_that_take_a_time_are_known() -> None:
    """A tenth one is found by itself; it needs its place in `expected_outputs`."""
    assert len(NAMES) == 9
    for name in NAMES:
        cls = getattr(taflow, name)
        assert tuple(inspect.signature(cls.append).parameters)[1:] == FIELDS
        assert tuple(inspect.signature(cls.extend).parameters)[1:] == FIELDS


def test_the_binding_takes_integers_alone_and_only_for_these_classes() -> None:
    """No other way leads from a date to Rust, where its unit would be lost."""
    folder = ROOT / "crates" / "taflow-python" / "src" / "indicators"
    found = set()
    for path in folder.glob("*.rs"):
        text = path.read_text(encoding="utf-8")
        if re.search(r"\bi64\b", text) and path.stem != "session_flags":
            found.update(re.findall(r"pub struct (\w+)", text))
    assert found == set(NAMES)
    prices = [np.ones(2)] * 5
    for name in NAMES:
        native = getattr(taflow._native, name)()
        for unit in LIBRARY:
            with pytest.raises(TypeError):
                native.extend(*prices, m8([1, 2], unit))
            with pytest.raises(TypeError):
                native.append(1.0, 1.0, 1.0, 1.0, 1.0, np.datetime64(1, unit))
        assert len(native) == 0


# --- The rules ----------------------------------------------------------------


def the_unit_changes_nothing(case: Case) -> None:
    column = FORMS[case.form].make(case.counts, case.unit)
    state = build(case.name, case.offset)
    assert state.extend(*np.array(case.prices).T, column) is state
    assert seen(state) == from_integers(case), "extend"


def test_taf21_r1_every_unit_and_library_gives_the_same() -> None:
    every_case("TAF21-R1", the_unit_changes_nothing)


def bar_by_bar_changes_nothing(case: Case) -> None:
    _, scalars = column_and_scalars(case.form, case.counts, case.unit)
    ticks = build(case.name, case.offset)
    for bar, time in zip(case.prices, scalars):
        assert ticks.append(*bar, time) is ticks
    assert seen(ticks) == from_integers(case), "append"
    # In parts, each in its own way.
    parts, start = build(case.name, case.offset), 0
    for end, way in case.cuts:
        if way == "append":
            for bar, time in zip(case.prices[start:end], scalars[start:end]):
                parts.append(*bar, time)
        elif start < end:
            column = FORMS[case.form].make(case.counts[start:end], case.unit)
            parts.extend(*np.array(case.prices[start:end]).T, column)
        start = end
    assert seen(parts) == from_integers(case), "in parts"


def test_taf21_r2_append_gives_what_extend_gives() -> None:
    every_case("TAF21-R2", bar_by_bar_changes_nothing)


def mixed(case: Case, rng: random.Random) -> list:
    """Say each time in a form and a unit of its own."""
    times = []
    for count in case.counts:
        time = instant(count, case.unit)
        choices = [int(time), m8([count], case.unit)[0]]
        for unit in NUMPY[2:]:
            size = Fraction(NANOSECONDS[unit])
            if (time / size).denominator == 1 and abs(time / size) <= LAST:
                choices.append(m8([int(time / size)], unit)[0])
        choices.append(pd.Timestamp(int(time), tz="Asia/Tokyo"))
        if time % 1000 == 0:
            choices.append(datetimes([int(time)], "ns")[0])
        times.append(rng.choice(choices))
    return times


def each_date_keeps_its_own_unit(case: Case) -> None:
    rng = random.Random(repr(case.counts))
    for form in (list, tuple, objects):
        times = form(mixed(case, rng))
        state = build(case.name, case.offset)
        state.extend(*np.array(case.prices).T, times)
        assert seen(state) == from_integers(case), f"{form.__name__} {times}"


def test_taf21_r3_a_list_is_converted_one_by_one() -> None:
    prices = [[1.0, 2.0, 1.0, 2.0, 1.0]] * 2
    case = Case("SessionRange", "numpy", "D", 0, [1, 2], prices, [])
    times = [np.datetime64(24, "h"), np.datetime64(2, "D")]
    state = build(case.name, 0).extend(*np.array(prices).T, times)
    assert seen(state) == from_integers(case)
    every_case("TAF21-R3", each_date_keeps_its_own_unit)


BAR = (1.0, 2.0, 0.5, 1.5, 3.0)


def refused(run: Callable[[], Any], unit: str | None, reason: str) -> str:
    with pytest.raises(ValueError) as caught:
        run()
    text = str(caught.value)
    assert reason in text, text
    assert unit is None or f"64[{unit}]" in text, text
    return text


class OnlyAnArray:
    """A column of a library that knows no more than the protocol of numpy."""

    def __init__(self, values: np.ndarray) -> None:
        self.values = values

    def __array__(self, dtype: Any = None, copy: Any = None) -> np.ndarray:
        return self.values if dtype is None else self.values.astype(dtype)


def test_other_shapes_of_a_date_keep_their_unit() -> None:
    prices = np.array([BAR, BAR]).T
    times = m8([1_700_000_000, 1_700_086_400], "s")
    meant = [1_700_000_000 * 10**9, 1_700_086_400 * 10**9]
    for name in NAMES:
        expected = seen(build(name, 0).extend(*prices, meant))
        for column in (deque(times), deque(times.tolist()), OnlyAnArray(times)):
            assert seen(build(name, 0).extend(*prices, column)) == expected
        # A type of pyarrow that nobody here knows.
        unknown = type("Unknown", (OnlyAnArray,), {"__module__": "pyarrow.lib"})
        assert seen(build(name, 0).extend(*prices, unknown(times))) == expected
        bare = type("Bare", (), {"__array_interface__": times.__array_interface__})()
        assert seen(build(name, 0).extend(*prices, bare)) == expected
        for shape in ((), (1,)):
            state = build(name, 0)
            for time in times:
                state.append(*BAR, np.full(shape, time))
            assert seen(state) == expected, shape
        # Its item is an integer, so int() reads picoseconds as nanoseconds.
        rest = np.array(m8([1], "ps")[0])
        refused(lambda: build(name, 0).append(*BAR, rest), "ps", REST)
        # A timedelta64 without a unit is a plain integer.
        plain = np.array([5, 7]).view("m8")
        expected = seen(build(name, 0).extend(*prices, [5, 7]))
        assert seen(build(name, 0).extend(*prices, plain)) == expected
        assert seen(build(name, 0).append(*BAR, plain[0]).append(*BAR, 7)) == expected


OUTSIDE = "outside the range of 64-bit nanoseconds, 1677-09-21 to 2262-04-11"


def ends_of_the_range(name: str, form: str, unit: str) -> None:
    low, high = limits(unit)
    bars = [list(BAR)] * 2
    case = Case(name, form, unit, 0, [low, high], bars, [(2, "append")])
    the_unit_changes_nothing(case)
    bar_by_bar_changes_nothing(case)
    for count in {low - 1, high + 1, -LAST, LAST} - {low, high, NO_TIME, 2**63}:
        try:
            column, scalars = column_and_scalars(form, [0, count], unit)
        except (ValueError, OverflowError):
            assert form != "numpy"
            continue  # The library itself has no such time.
        state = build(name, 0)
        refused(lambda: state.extend(*np.array(bars).T, column), unit, OUTSIDE)
        refused(lambda: state.append(*BAR, scalars[1]), unit, OUTSIDE)


@pytest.mark.parametrize("name", NAMES)
def test_taf21_r4_the_range_ends_where_64_bits_end(name: str) -> None:
    units = [u for u in NUMPY + MULTIPLES if split(u)[1] not in ("ps", "fs", "as")]
    for unit in [*units, "20000W", "1000000W"]:
        ends_of_the_range(name, "numpy", unit)
        ends_of_the_range(name, "list of datetime64", unit)
    for form in ("pandas", "pandas UTC", "list of Timestamp", "polars", "arrow zone"):
        for unit in FORMS[form].units:
            ends_of_the_range(name, form, unit)
    prices = np.array([BAR, BAR]).T
    for unit in LIBRARY:  # pandas has no local time of the ends for a single bar.
        ends = m8(list(limits(unit)), unit)
        state = build(name, 0).extend(*prices, in_zone(pd.Series(ends)))
        assert seen(state) == seen(build(name, 0).extend(*prices, ends))
    for time in (datetime.min, datetime.max, datetime(2262, 4, 12), date.max):
        refused(lambda: build(name, 0).append(*BAR, time), None, OUTSIDE)
        refused(lambda: build(name, 0).extend(*prices, [0, time]), None, OUTSIDE)
    for zone in (-1439, 1439):  # In UTC such a time is out of the range of datetime.
        far = timezone(timedelta(minutes=zone))
        for time in (datetime.min, datetime.max):
            time = time.replace(tzinfo=far)
            refused(lambda: build(name, 0).append(*BAR, time), "us", OUTSIDE)
    # The number of NaT is no instant either when another count leads to it.
    lowest = m8([0, -(2**62)], "2ns")
    refused(lambda: build(name, 0).extend(*prices, lowest), "2ns", OUTSIDE)
    refused(lambda: build(name, 0).append(*BAR, lowest[1]), "2ns", OUTSIDE)


REST = "no whole number of nanoseconds"


@pytest.mark.parametrize("name", NAMES)
def test_taf21_r5_a_rest_below_a_nanosecond_is_refused(name: str) -> None:
    prices = np.array([BAR, BAR]).T
    for unit, parts in (("ps", 1000), ("fs", 10**6), ("as", 10**9), ("1500ps", 2)):
        for kind in "Mm":
            for count in (1, -1, parts - 1, parts + 1, -parts - 1, 11 * parts // 2):
                times = np.array([parts, count]).view(f"{kind}8[{unit}]")
                state = build(name, 0)
                refused(lambda: state.extend(*prices, times), unit, REST)
                refused(lambda: state.extend(*prices, list(times)), unit, REST)
                refused(lambda: state.append(*BAR, times[1]), unit, REST)
        for count in (0, parts, -parts, 7 * parts):
            case = Case(name, "numpy", unit, 0, [count], [list(BAR)], [(1, "append")])
            the_unit_changes_nothing(case)
            bar_by_bar_changes_nothing(case)
    for unit in ("Y", "M"):
        times = np.array([0, 1], dtype=np.int64).view(f"m8[{unit}]")
        state = build(name, 0)
        refused(lambda: state.extend(*prices, times), unit, "no fixed length")
        refused(lambda: state.append(*BAR, times[1]), unit, "no fixed length")


def missing_times() -> list[tuple[str, Any, Any]]:
    """Return columns with a missing time in the second place, and it alone."""
    found = []
    for unit in NUMPY:
        nat = np.datetime64("NaT", unit)
        found.append((unit, m8([0, NO_TIME], unit), nat))
        found.append((unit, [np.datetime64(0, unit), nat], nat))
    for unit in NUMPY[2:]:
        nat = np.timedelta64("NaT", unit)
        found.append((unit, np.array([0, NO_TIME]).view(f"m8[{unit}]"), nat))
    for unit in LIBRARY:
        series = pd.Series(m8([0, NO_TIME], unit))
        null = pa.array([0, None], pa.int64()).cast(pa.timestamp(unit))
        found += [
            (unit, series, series[1]),
            (unit, in_zone(series), pd.NaT),
            (unit, arrow_dtype(null), pd.NaT),
            (unit, null, pd.NaT),
            (unit, pa.chunked_array([null[:1], null[1:]]), pd.NaT),
            (unit, null.cast(pa.timestamp(unit, "UTC")), pd.NaT),
            (unit, null.dictionary_encode(), pd.NaT),
            (unit, in_chunks(null.dictionary_encode()), pd.NaT),
            (unit, marked(null), pd.NaT),
        ]
    for unit in LIBRARY[1:]:
        found.append((unit, polars([0, None], unit), pd.NaT))
    days = pa.array([0, None], pa.int32()).cast(pa.date32())
    found += [("D", days, pd.NaT), ("D", arrow_dtype(days), pd.NaT)]
    found.append(("D", pl.Series([0, None]).cast(pl.Date), pd.NaT))
    one = datetime(2024, 1, 1)
    for nothing in (None, float("nan"), pd.NaT, np.datetime64("NaT")):
        found.append((None, [one, nothing], pd.NaT))
    return found


@pytest.mark.parametrize("name", NAMES)
def test_taf21_r6_a_missing_time_is_no_instant(name: str) -> None:
    prices = np.array([BAR, BAR]).T
    for unit, column, one in missing_times():
        state = build(name, 0)
        text = refused(lambda: state.extend(*prices, column), None, "is missing")
        assert unit is None or f"64[{unit}]" in text or "among dates" in text, text
        refused(lambda: state.append(*BAR, one), None, "is missing")


@pytest.mark.parametrize("name", NAMES)
def test_taf21_r7_a_refused_time_leaves_the_object_as_it_was(name: str) -> None:
    bars = 5
    prices = np.array([BAR] * bars).T * np.linspace(1.0, 2.0, bars)
    good = m8([19_000 + at for at in range(bars)], "D")
    bad = {
        "missing": m8([19_100, 19_101, 19_102, 19_103, NO_TIME], "D"),
        "outside": m8([19_100, 19_101, 19_102, 19_103, 10**6], "D"),
        "rest": m8([0, 1000, 2000, 3000, 3001], "ps"),
        "list": [*good[1:], datetime.max],
    }
    for column in bad.values():
        state, twin = build(name, 0), build(name, 0)
        for one in (state, twin):
            one.extend(*prices, good)
        before = seen(state)
        with pytest.raises(ValueError):
            state.extend(*prices, column)
        assert seen(state) == before == seen(twin)
        with pytest.raises(ValueError):
            state.append(*BAR, column[-1])
        assert seen(state) == before
        # And it goes on like one that was never asked.
        for one in (state, twin):
            one.append(*BAR, np.datetime64(19_005, "D"))
        assert seen(state) == seen(twin)


def integers_mean_nanoseconds(case: Case) -> None:
    times = nanoseconds(case)
    as_calculated(case.name, case.offset, case.prices, times)
    expected = from_integers(case)
    prices = np.array(case.prices).T
    array = np.array(times, dtype=np.int64)
    same = [times, tuple(times), array.astype(">i8"), np.repeat(array, 2)[::2]]
    same += [pd.Series(array), pl.Series(array), pa.array(array), objects(times)]
    same += [[str(one) for one in times], [np.int64(one) for one in times]]
    for column in same:
        state = build(case.name, case.offset).extend(*prices, column)
        assert seen(state) == expected, type(column)
    for convert in (int, str, np.int64):
        state = build(case.name, case.offset)
        for bar, time in zip(case.prices, times):
            state.append(*bar, convert(time))
        assert seen(state) == expected, convert


PLAIN = [
    ([1.9, 2.1], [1, 2]),
    ([True, False], [1, 0]),
    (np.array([2**64 - 1, 5], dtype=np.uint64), [-1, 5]),
    (range(2), [0, 1]),
    (["7", 8], [7, 8]),
]
# Python says "int too large" on Linux and macOS, and "int too big" on Windows.
TOO_LARGE = "int too "
PLAIN_REFUSED = [
    ([2**63, 0], OverflowError, TOO_LARGE),
    (["x", 0], ValueError, "input must be an integer one-dimensional series"),
    ([None, 0], ValueError, "input must be an integer one-dimensional series"),
    ([[1, 2]], ValueError, "input must be one-dimensional"),
    (np.array([[1, 2]]), ValueError, "input must be one-dimensional"),
    (m8([1, 2], "us").reshape(1, 2), ValueError, "input must be one-dimensional"),
    (m8([1, NO_TIME], "us").reshape(1, 2), ValueError, "must be one-dimensional"),
    (np.datetime64(1, "us"), ValueError, "input must be one-dimensional"),
    (5, ValueError, "input must be one-dimensional"),
    ([1, 2, 3], ValueError, "must have equal lengths"),
    (m8([1], "us"), ValueError, "must have equal lengths"),
    (pa.array([1, None]), ValueError, "zero_copy_only was True"),
    (pd.DataFrame({"a": [1, 2], "b": [1, 2]}), ValueError, "column is required"),
    ([timedelta(1), timedelta(2)], ValueError, "input must be an integer"),
]


def test_taf21_r8_a_plain_number_means_what_it_meant() -> None:
    prices = np.array([BAR, BAR]).T
    for name in NAMES:
        for column, meant in PLAIN:
            state = build(name, 0).extend(*prices, column)
            array = np.array(meant, dtype=np.int64)
            assert seen(state) == seen(build(name, 0).extend(*prices, array)), column
        for column, error, text in PLAIN_REFUSED:
            state = build(name, 0)
            with pytest.raises(error, match=re.escape(text)):
                state.extend(*prices, column)
            assert len(state) == 0
        for value, meant in ((5.9, 5), ("5", 5), (True, 1), (np.uint8(5), 5)):
            state, twin = build(name, 0), build(name, 0)
            assert seen(state.append(*BAR, value)) == seen(twin.append(*BAR, meant))
        for value, error, text in (
            (None, TypeError, "int() argument must be"),
            (timedelta(1), TypeError, "int() argument must be"),
            (float("nan"), ValueError, "cannot convert float NaN to integer"),
            ("x", ValueError, "invalid literal for int()"),
            (2**63, OverflowError, TOO_LARGE),
        ):
            with pytest.raises(error, match=re.escape(text)):
                build(name, 0).append(*BAR, value)
        try:  # The versions of numpy differ in whether this is an integer.
            meant = int(np.array([5]))
        except TypeError:
            with pytest.raises(TypeError):
                build(name, 0).append(*BAR, np.array([5]))
        else:
            assert len(build(name, 0).append(*BAR, np.array([meant]))) == 1
        build(name, 0).extend(*np.empty((5, 0)), np.empty(0, dtype="M8[us]"))
    every_case("TAF21-R8", integers_mean_nanoseconds)


# --- Pipelines ----------------------------------------------------------------


class Recorder:
    """A state of a user that keeps what it gets."""

    def __init__(self) -> None:
        self.seen: list[Any] = []

    def append(self, value: Any) -> float:
        self.seen.append(value)
        return 0.0


class Graph(NamedTuple):
    pipe: Any
    states: list[Any]
    recorder: Recorder
    from_rows: list[Any]


def graph(case: Case, *readers: str, skip_nan: bool = False) -> Graph:
    """Feed two nodes with the time, beside other readers of the column."""
    pipe, states = TAPipeline(), []
    prices = [pipe.source(name) for name in FIELDS[:-1]]
    time = pipe.source("timestamp")
    named = pipe.expression("named", time)
    for name, source in ((case.name, time), (NAMES[0], named)):
        states.append(build(name, case.offset))
        node = pipe.indicator(name, states[-1], *prices, source, skip_nan=skip_nan)
        width = node._width
        pipe.output(f"out {len(states)}", node[0] if width else node * 1.0)
    made = Graph(pipe, states, Recorder(), [])
    if "state" in readers:
        pipe.output("seen", pipe.indicator("seen", made.recorder, time))
    if "output" in readers:
        pipe.output("time", time)
        pipe.output("next", time + 1)
    if "function" in readers:

        def look(row: Any) -> float:
            made.from_rows.append(row["timestamp"])
            return 0.0

        pipe.output("look", TAExpr(look, (states and time,)))
    return made


def rows_of(case: Case, column: Any) -> dict[str, Any]:
    return {**dict(zip(FIELDS, np.array(case.prices).T)), "timestamp": column}


def the_nodes_get_the_time(case: Case) -> None:
    column, scalars = column_and_scalars(case.form, case.counts, case.unit)
    expected = [from_integers(case), from_integers(case._replace(name=NAMES[0]))]
    whole = graph(case)
    result = whole.pipe.extend(rows_of(case, column))
    assert [seen(one) for one in whole.states] == expected, "extend"
    parts, start, ends = graph(case), 0, []
    for end, way in case.cuts:
        if way == "append":
            for bar, time in zip(case.prices[start:end], scalars[start:end]):
                ends.append(
                    parts.pipe.append({**dict(zip(FIELDS, bar)), "timestamp": time})
                )
        elif start < end:
            part = case._replace(
                counts=case.counts[start:end], prices=case.prices[start:end]
            )
            some = FORMS[case.form].make(part.counts, case.unit)
            made = parts.pipe.extend(rows_of(part, some))
            ends += [dict(zip(made, bar)) for bar in zip(*made.values())]
        start = end
    assert [seen(one) for one in parts.states] == expected, "in parts"
    for name, values in result.items():
        np.testing.assert_array_equal(values, [one[name] for one in ends])


def test_taf21_r9_the_timestamp_of_a_node_is_the_same_in_every_unit() -> None:
    every_case("TAF21-R9", the_nodes_get_the_time)


# Those that a pipeline takes as numbers, too.
AS_NUMBERS = "numpy, numpy strided, numpy timedelta64, list of datetime64, pandas, "
AS_NUMBERS += "pandas index, pandas frame, polars, polars zone, polars frame, "
AS_NUMBERS += "polars Date, arrow, arrow zone, arrow chunks"
COUNTED = [pair for pair in PAIRS if pair[0] in AS_NUMBERS.split(", ")]
try:
    arrow([0], "us", "UTC").to_numpy()
except pa.ArrowInvalid:  # Old versions copy a time in a time zone, or refuse to.
    COUNTED = [pair for pair in COUNTED if pair[0] != "arrow zone"]
READERS = [("state",), ("output",), ("function",), ("state", "output", "function")]


def the_others_get_the_count(case: Case) -> None:
    rng = random.Random(repr(case.counts))
    form, unit = rng.choice(COUNTED)
    counts = draw_counts(rng, unit, case.offset, len(case.counts))
    case = case._replace(form=form, unit=unit, counts=counts)
    readers = rng.choice(READERS)
    made = graph(case, *readers)
    result = made.pipe.extend(rows_of(case, FORMS[form].make(counts, unit)))
    expected = [from_integers(case), from_integers(case._replace(name=NAMES[0]))]
    assert [seen(one) for one in made.states] == expected, "timestamps"
    # Floats, or exact integers as soon as float64 would round one of them.
    kind = float if all(int(float(one)) == one for one in counts) else int
    if "state" in readers:
        assert made.recorder.seen == counts
        assert all(isinstance(one, kind) for one in made.recorder.seen)
    if "function" in readers:
        assert made.from_rows == counts
    if "output" in readers:
        assert result["time"].tolist() == [float(one) for one in counts]
        assert result["next"].tolist() == [float(kind(one) + 1) for one in counts]
    # The graph goes on with what it had.
    bar = {**dict(zip(FIELDS, BAR)), "timestamp": 5}
    if "output" in readers:
        assert made.pipe.append(bar)["time"] == 5


def test_taf21_r10_every_other_reader_gets_the_count_of_the_column() -> None:
    every_case("TAF21-R10", the_others_get_the_count)


def test_an_output_of_the_column_itself_is_its_count() -> None:
    case = Case(NAMES[0], "numpy", "s", 0, [5, 90_000], [list(BAR)] * 2, [])
    made = graph(case)
    made.pipe.output("time", made.pipe.source("timestamp"))
    result = made.pipe.extend(rows_of(case, m8(case.counts, "s")))
    assert result["time"].tolist() == case.counts
    assert seen(made.states[0]) == from_integers(case)


def test_a_column_that_is_not_there_is_named_by_the_first_bar() -> None:
    case = Case(NAMES[0], "numpy", "s", 0, [], [list(BAR)], [])
    rows = rows_of(case, None)
    del rows["timestamp"]
    with pytest.raises(KeyError, match="timestamp"):
        graph(case).pipe.extend(rows)
    empty = {name: [] for name in rows}
    assert [len(one) for one in graph(case).pipe.extend(empty).values()] == [0, 0]


def test_an_expression_loses_the_unit() -> None:
    """It gives a number, as the page says, so the way around of 0.1 still works."""
    counts = [5 * 10**9, 9 * 10**10]
    case = Case(NAMES[0], "numpy", "us", 0, counts, [list(BAR)] * 2, [])
    for scale in (1, 1000):
        pipe, state = TAPipeline(), build(case.name, 0)
        sources = [pipe.source(name) for name in FIELDS[:-1]]
        time = pipe.source("timestamp") * scale
        pipe.output("out", pipe.indicator("x", state, *sources, time))
        pipe.extend(rows_of(case, m8(case.counts, "us")))
        meant = [one * scale for one in case.counts]
        twin = build(case.name, 0).extend(*np.array(case.prices).T, meant)
        assert seen(state) == seen(twin)


def test_a_class_made_from_one_of_taflow_reads_a_time() -> None:

    class Mine(taflow.SessionVolumeWeightedAveragePrice):
        pass

    case = Case(
        "SessionVolumeWeightedAveragePrice",
        "numpy",
        "s",
        0,
        [0, 86_400, 86_401],
        [list(BAR), [2.0, 3.0, 2.0, 2.0, 1.0], [9.0, 9.0, 8.0, 8.0, 4.0]],
        [],
    )
    pipe, state = TAPipeline(), Mine()
    node = pipe.indicator("x", state, *[pipe.source(name) for name in FIELDS])
    pipe.output("x", node)
    pipe.extend(rows_of(case, m8(case.counts, "s")))
    assert seen(state) == from_integers(case)


@pytest.mark.parametrize("name", NAMES)
def test_a_pipeline_refuses_a_time_before_the_first_bar(name: str) -> None:
    for column, text in (
        (m8([0, NO_TIME], "us"), "is missing"),
        (m8([0, LAST], "us"), OUTSIDE),
        (m8([0, 1], "ps"), REST),
        (pa.array([0, None], pa.int64()).cast(pa.timestamp("s")), "is missing"),
    ):
        for readers in ((), ("state",)):
            case = Case(name, "", "", 0, [0, 0], [list(BAR)] * 2, [])
            made = graph(case, *readers)
            before = [seen(one) for one in made.states]
            if readers and not isinstance(column, np.ndarray):
                continue  # As a number this column is refused in its own words.
            refused(lambda: made.pipe.extend(rows_of(case, column)), None, text)
            assert [seen(one) for one in made.states] == before
            assert made.recorder.seen == []
            with pytest.raises(ValueError, match=re.escape(text)):
                time = column[1] if isinstance(column, np.ndarray) else pd.NaT
                made.pipe.append({**dict(zip(FIELDS, BAR)), "timestamp": time})


def test_skip_nan_leaves_out_a_bar_without_a_time() -> None:
    """In `extend` as in `append`, where a NaT is not equal to itself."""
    times = m8([0, NO_TIME, 90_000], "s")
    case = Case("OvernightGap", "", "", 0, [], [list(BAR)] * 3, [])
    for column in (times, pd.Series(times), list(times), [0, None, times[2]]):
        whole = graph(case, skip_nan=True)
        whole.pipe.extend(rows_of(case, column))
        ticks = graph(case, skip_nan=True)
        for bar, time in zip(case.prices, times):
            ticks.pipe.append({**dict(zip(FIELDS, bar)), "timestamp": time})
        expected = [seen(one) for one in ticks.states]
        assert [seen(one) for one in whole.states] == expected
        assert len(whole.states[0]) == 2
    beside = graph(case, skip_nan=True)
    prices = [beside.pipe.source(name) for name in FIELDS]
    plain = build("OvernightGap", 0)
    beside.pipe.output("plain", beside.pipe.indicator("plain", plain, *prices))
    refused(lambda: beside.pipe.extend(rows_of(case, times)), "s", "is missing")


def test_a_column_that_only_a_time_can_read_stays_refused_for_others() -> None:
    zone = in_zone(pd.Series(m8([0, 1], "us")))
    case = Case(NAMES[0], "", "", 0, [], [list(BAR)] * 2, [])
    graph(case).pipe.extend(rows_of(case, zone))
    for reader in ("state", "output", "function"):
        made = graph(case, reader)
        with pytest.raises(ValueError, match="input must be a numeric one-dimensional"):
            made.pipe.extend(rows_of(case, zone))
        assert len(made.states[0]) == 0


# --- AdaptInput ---------------------------------------------------------------


def adapters(form: str) -> tuple[str, ...]:
    own = {"arrow": ("arrow",), "polars": ("polars",)}
    return ("numpy", "list", *own.get(form.split()[0], ()))


def adapted_as_nanoseconds(case: Case) -> None:
    column = FORMS[case.form].make(case.counts, case.unit)
    is_length = case.form in ("numpy timedelta64", "arrow duration")  # And no date.
    meant = case.counts if is_length else nanoseconds(case)
    expected = np.array(meant, dtype=np.int64).astype(np.float64)
    for adapter in adapters(case.form):
        values = AdaptInput(column, adapter=adapter)
        assert (values.dtype, values.ndim) == (np.float64, 1), adapter
        assert values.flags["C_CONTIGUOUS"], adapter
        assert values.tobytes() == expected.tobytes(), adapter


def test_taf21_r11_adapt_input_gives_nanoseconds_as_float64() -> None:
    every_case("TAF21-R11", adapted_as_nanoseconds)
    lowest = float(NO_TIME)
    for unit in LIBRARY:
        times = m8([10**9, NO_TIME], unit)
        expected = [float(10**9 * NANOSECONDS[unit]), lowest]
        frame = pd.DataFrame({"time": times, "close": [1.0, 2.0]})
        assert AdaptInput(frame, column="time").tolist() == expected
        assert AdaptInput(list(times), adapter="list").tolist() == expected
        table = pa.table({"time": pa.array(times), "close": [1.0, 2.0]})
        assert AdaptInput(table, adapter="arrow", column="time").tolist() == expected
        for zone in (None, "UTC") if unit != "s" else ():
            dates = polars([10**9, None], unit, zone)
            some = pl.DataFrame({"close": [1.0, 2.0], "time": dates})
            values = AdaptInput(some, adapter="polars", column="time")
            assert values.tolist() == expected
        # A length of time is a number of its unit, and no date.
        spans = times.astype(np.int64).view(f"m8[{unit}]")
        assert AdaptInput(spans).tolist() == [1e9, lowest]
    refused(lambda: AdaptInput(m8([LAST], "s")), "s", OUTSIDE)


# --- session_flags --------------------------------------------------------------


def one_session_for_one_instant(case: Case) -> None:
    rng = random.Random(repr(case.counts))
    times = []
    for count in case.counts:
        time = instant(count, case.unit)
        times.append([])
        for unit in NUMPY[2:]:
            counted = time / Fraction(NANOSECONDS[unit])
            if counted.denominator == 1 and abs(counted) <= LAST:
                times[-1].append(m8([int(counted)], unit)[0])
    ids = [rng.choice(one) for one in times]
    instants = nanoseconds(case)
    expected = [True] + [a != b for a, b in zip(instants, instants[1:])]
    for form in (list, tuple, objects, lambda some: pd.Series(some, dtype=object)):
        assert SessionFlags(form(ids)).tolist() == expected, ids
    column = m8(case.counts, case.unit)
    assert SessionFlags(column).tolist() == expected


def test_taf21_r12_equal_instants_are_one_session() -> None:
    d = np.datetime64
    for ids, expected in (
        ([d(1, "D"), d(24, "h"), d(1, "h")], [True, False, True]),
        ([d(1, "Y"), d(12, "M"), d(365, "D")], [True, False, False]),
        # Too far away for 64 bits of nanoseconds.
        ([d(10**6, "D"), d(24 * 10**6, "h"), d(10**6, "h")], [True, False, True]),
        ([d(10**6, "Y"), d(12 * 10**6, "M")], [True, False]),
        ([None, d(1, "D"), d(24, "h"), None, None], [True, True, False, True, True]),
        ([d("NaT", "D"), d("NaT", "h"), d(0, "h")], [True, False, True]),
        ([np.timedelta64(1, "D"), np.timedelta64(24, "h")], [True, False]),
        # One unit: by the counts, as before.
        ([5, d(5, "us"), d(5, "us")], [True, False, False]),
    ):
        assert SessionFlags(ids).tolist() == expected, ids
    for shape in ((), (1, 2)):
        with pytest.raises(TypeError, match="dimensionality mismatch"):
            SessionFlags(np.full(shape, None, dtype=object))
    every_case("TAF21-R12", one_session_for_one_instant)


# --- The ends of the range ------------------------------------------------------


@pytest.mark.parametrize("name", NAMES)
def test_taf21_r13_an_offset_does_not_leave_the_range(name: str) -> None:
    for offset in (0, 1, -1, 345, 1439, -1439, 1440, 2**31 - 1, -(2**31)):
        prices = draw_prices(random.Random(offset), 4)
        for end in (NO_TIME, LAST):
            # The last time whose local one is in 64 bits, and those of its day after it.
            edge = max(NO_TIME, min(LAST, end - offset * MINUTE))
            near = (edge - 1, edge, edge + 1, end)
            times = sorted(max(NO_TIME, min(LAST, time)) for time in near)
            as_calculated(name, offset, prices, times)


# --- Optional libraries ---------------------------------------------------------


def test_taf21_r14_no_library_is_loaded_that_the_caller_does_not_use() -> None:
    program = f"""
import datetime, sys
import numpy as np, taflow
from taflow.op import AdaptInput, SessionFlags, TAPipeline
now = datetime.datetime(2024, 1, 2)
for name in {NAMES!r}:
    state = getattr(taflow, name)()
    prices = [np.ones(2)] * 5
    state.extend(*prices, np.array([1, 2], "M8[us]")).extend(*prices, [now, now])
    state.append(1, 1, 1, 1, 1, now).append(1, 1, 1, 1, 1, np.datetime64(9, "s"))
AdaptInput(np.array([1, 2], "M8[us]")), SessionFlags([np.datetime64(9, "s")])
pipe = TAPipeline()
fields = [pipe.source(name) for name in "ohlcvt"]
pipe.output("gap", pipe.indicator("gap", taflow.OvernightGap(), *fields))
pipe.extend({{**dict.fromkeys("ohlcv", np.ones(2)), "t": [now, now]}})
print(sorted({{"pandas", "polars", "pyarrow"}} & set(sys.modules)))
"""
    done = subprocess.run(
        [sys.executable, "-c", program], capture_output=True, text=True, timeout=120
    )
    assert (done.stdout.strip(), done.returncode) == ("[]", 0), done.stderr
