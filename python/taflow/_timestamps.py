"""Dates and times with a unit as Unix nanoseconds, which an integer timestamp is.

The indicators and the pipeline share these functions. All arithmetic is of whole
numbers, so an instant is converted exactly or refused.
"""

from __future__ import annotations

from collections.abc import Sequence
from datetime import date, datetime, timedelta
from math import gcd
from typing import Any

import numpy as np

from ._series import as_float64_series, as_int64_series, one_column

# The count of a NaT. The range of instants is that of datetime64[ns].
NO_TIME = -(2**63)
_LAST = 2**63 - 1

_NANOSECOND = 10**9  # In attoseconds, the unit in which every other one is whole.
_SECOND = 10**9 * _NANOSECOND
_ATTOSECONDS = {
    "W": 7 * 86_400 * _SECOND,
    "D": 86_400 * _SECOND,
    "h": 3_600 * _SECOND,
    "m": 60 * _SECOND,
    "s": _SECOND,
    "ms": 10**6 * _NANOSECOND,
    "us": 10**3 * _NANOSECOND,
    "ns": _NANOSECOND,
    "ps": 10**6,
    "fs": 10**3,
    "as": 1,
    "generic": _NANOSECOND,  # A timedelta64 without a unit is a plain integer.
}
_MICROSECONDS = np.dtype("M8[us]")
_DAYS = np.dtype("M8[D]")
_INTEGERS = np.dtype(np.int64)
_EPOCH = datetime(1970, 1, 1)
# What carries a unit. A Timestamp of pandas is a datetime, and a datetime a date.
_DATES = (np.datetime64, date)
_COUNTS = (np.datetime64, np.timedelta64, date)


def as_timestamp(timestamp: Any) -> int:
    """Return the timestamp of one bar in Unix nanoseconds.

    A datetime64, a datetime, a date or a Timestamp of pandas is converted, one
    without a time zone as UTC. Anything else is what ``int`` makes of it.

    Raises
    ------
    ValueError
        The instant is missing, or no whole number of nanoseconds in 64 bits.
    """
    if isinstance(timestamp, np.ndarray) and timestamp.dtype.kind in "mM":
        if timestamp.size == 1:
            timestamp = timestamp.reshape(1)[0]
    if not isinstance(timestamp, _COUNTS):
        return int(timestamp)
    return _nanoseconds(*_count(timestamp))


def as_timestamp_series(values: Any) -> np.ndarray:
    """Return a column of timestamps as contiguous int64 Unix nanoseconds.

    Dates are converted from the unit that they carry, those of a list one by one.
    Everything else goes through `as_int64_series`: an integer has no unit.

    Raises
    ------
    ValueError
        An instant is missing, or no whole number of nanoseconds in 64 bits.
    """
    if getattr(values, "dtype", None) is _INTEGERS:
        return as_int64_series(values)  # Only quicker: the rest would do the same.
    converted = in_nanoseconds(one_column(values))
    return as_int64_series(values if converted is None else converted)


def dates_as_float64(values: Any) -> np.ndarray | None:
    """Return a column of dates as float64 nanoseconds, or None for another column.

    A NaT is the lowest number of 64 bits, as numpy has it. A timedelta64 is a
    length of time and no date.
    """
    converted = in_nanoseconds(values, missing_ok=True, durations=False)
    return None if converted is None else as_float64_series(converted)


def in_nanoseconds(
    values: Any, *, missing_ok: bool = False, durations: bool = True
) -> np.ndarray | list | None:
    """Return a column with its dates as nanoseconds, or None if it holds no date.

    A list gives a list in which only the dates are replaced. A missing date is an
    error, or with ``missing_ok`` the number ``NO_TIME``.
    """
    values = _with_unit(values)
    if isinstance(values, np.ndarray):
        if values.ndim != 1:  # Refused with the words for any other matrix.
            return None
        if values.dtype.kind == "M" or (durations and values.dtype.kind == "m"):
            return _array_in_nanoseconds(values, missing_ok)
        if values.dtype.kind != "O":
            return None
        values = values.tolist()
    dated = _COUNTS if durations else _DATES
    if not any(issubclass(kind, dated) for kind in set(map(type, values))):
        return None

    def convert(one: Any) -> Any:
        if isinstance(one, dated):
            return _nanoseconds(*_count(one), missing_ok)
        if one is None or (isinstance(one, float) and one != one):
            if not missing_ok:
                raise ValueError(f"a timestamp is missing: {one} among dates")
        return one

    return [convert(one) for one in values]


def attoseconds(one: Any) -> int:
    """Return a date in a unit in which every other one is whole, for a comparison.

    ``NO_TIME`` for a NaT.
    """
    count, dtype = _count(one)
    return count if count == NO_TIME else _attoseconds(count, dtype)


def _with_unit(values: Any) -> Any:
    """Return a column as an array of numpy, in which each date has its unit.

    Only a list or another sequence of Python stays as it is. pandas makes objects
    of times in a time zone and of dates of pyarrow, and pyarrow refuses to copy a
    date32. All of them give their counts here.
    """
    dtype = getattr(values, "dtype", None)
    if hasattr(dtype, "pyarrow_dtype"):
        values = getattr(values, "array", values).__arrow_array__()
    elif getattr(dtype, "kind", None) == "M" and not isinstance(dtype, np.dtype):
        return values.to_numpy(dtype=f"M8[{dtype.unit}]")  # pandas, in a time zone.
    if type(values).__module__.startswith("pyarrow"):
        return _from_arrow(values)
    if hasattr(values, "to_numpy"):
        return values.to_numpy()
    if not isinstance(values, Sequence):
        return np.asarray(values)
    return values


def _from_arrow(values: Any) -> np.ndarray:
    """Return an Arrow array as one of numpy, in which each date has its unit.

    Dates are made from their integers, as old versions of pyarrow make nanoseconds
    of a time in a time zone, in 64 bits.
    """
    kind = getattr(values, "type", None)
    if str(kind).startswith("dictionary<"):
        kind = kind.value_type
    name = str(kind).split("[")[0]
    if name not in ("timestamp", "duration", "date32", "date64"):
        return np.asarray(values)  # Which has the unit of dates in runs, too.
    if name == "date32":
        counts, unit = values.cast("int32").cast("int64"), "D"
    else:
        counts, unit = values.cast("int64"), getattr(kind, "unit", "ms")
    code = "m8" if name == "duration" else "M8"
    return np.asarray(counts.fill_null(NO_TIME)).astype(f"{code}[{unit}]")


def _array_in_nanoseconds(dates: np.ndarray, missing_ok: bool) -> np.ndarray:
    """Return the counts of a datetime64 or timedelta64 array in nanoseconds."""
    dtype, counts = dates.dtype, dates.astype(np.int64)
    unit, many = np.datetime_data(dtype)
    size = many * _ATTOSECONDS.get(unit, 0)
    if not 0 < size <= _LAST * _NANOSECOND:
        # A year or a month, or a unit that is itself too large for 64 bits.
        exact = [_nanoseconds(one, dtype, missing_ok) for one in counts]
        return np.array(exact, dtype=np.int64)

    # One count is `times` nanoseconds, or `parts` of them are one.
    shared = gcd(size, _NANOSECOND)
    times, parts = size // shared, _NANOSECOND // shared
    is_missing = counts == NO_TIME
    whole, rest = np.divmod(counts, parts) if parts > 1 else (counts, 0)
    is_refused = (np.abs(whole) > _LAST // times) | (rest != 0)
    is_refused = is_refused & ~is_missing if missing_ok else is_refused | is_missing
    if is_refused.any():
        _nanoseconds(counts[is_refused.argmax()], dtype)  # Says why.
    return np.where(is_missing, NO_TIME, whole * times)


def _nanoseconds(count: Any, dtype: np.dtype, missing_ok: bool = False) -> int:
    """Return one count of a datetime64 or timedelta64 type in nanoseconds."""
    count = int(count)
    if count == NO_TIME:
        if missing_ok:
            return NO_TIME
        raise ValueError(f"a timestamp is missing: NaT or a null in {dtype.name}")
    whole, rest = divmod(_attoseconds(count, dtype), _NANOSECOND)
    if rest:
        raise ValueError(
            f"timestamp {count} in {dtype.name} is no whole number of nanoseconds"
        )
    if abs(whole) > _LAST:
        raise ValueError(
            f"timestamp {count} in {dtype.name} is outside the range of 64-bit "
            "nanoseconds, 1677-09-21 to 2262-04-11"
        )
    return whole


def _attoseconds(count: int, dtype: np.dtype) -> int:
    """Return the attoseconds of a count, without a limit."""
    unit, many = np.datetime_data(dtype)
    if unit not in ("Y", "M"):
        return count * many * _ATTOSECONDS[unit]
    if dtype.kind == "m":
        raise ValueError(f"{dtype.name} has no fixed length in nanoseconds")
    years, month = divmod(count * many * (12 if unit == "Y" else 1), 12)
    # The calendar repeats after 400 years, which are 146,097 days.
    cycles, year = divmod(years, 400)
    days = (date(1970 + year, month + 1, 1) - _EPOCH.date()).days
    return (days + cycles * 146_097) * _ATTOSECONDS["D"]


def _count(one: Any) -> tuple[int, np.dtype]:
    """Return the count since 1970 in UTC, and the type that tells its unit."""
    if hasattr(one, "to_datetime64"):  # pandas, to the nanosecond.
        one = one.to_datetime64()
    if isinstance(one, (np.datetime64, np.timedelta64)):
        return int(one.astype(np.int64)), one.dtype
    if not isinstance(one, datetime):
        return (one - _EPOCH.date()).days, _DAYS
    since = one.replace(tzinfo=None) - _EPOCH - (one.utcoffset() or timedelta(0))
    return since // timedelta(microseconds=1), _MICROSECONDS
