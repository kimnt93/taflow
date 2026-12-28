"""Session-boundary helper compatibility surface."""

from typing import Any

import numpy as np

from ._native import session_flags_array as _native_session_flags
from ._timestamps import attoseconds
from .indicators.session_extrema import SessionExtrema

_DATES = (np.datetime64, np.timedelta64)


def session_flags(session_id: Any) -> np.ndarray:
    """Return true at the first bar and whenever the session identifier changes.

    Integers are compared exactly, also those above 2**53, which float64 rounds. So
    are datetime64 and timedelta64, by their count in the unit of the column: two
    times one nanosecond apart are two sessions, and times in a time zone are
    compared in UTC. Dates of a list that have different units are compared as times.

    A missing identifier (``None``, a NaN, or a null beside integers) differs from
    every other one and from another missing one. A ``NaT`` differs from every other
    one, but not from another ``NaT``; in a pandas column of pyarrow dates it is a
    null.

    Everything else is compared as float64: numbers as text, integers in a list with
    floats, and integers beside a missing one in a pandas category.
    """
    dtype = getattr(session_id, "dtype", None)
    kind = getattr(dtype, "kind", None)
    if isinstance(session_id, (np.ndarray, list, tuple)):
        values = session_id
    elif dtype is None:  # A range, a memoryview, an array of pyarrow, ...
        values = np.asarray(session_id)
        if values.dtype.kind not in "iumM":
            values = np.asarray(session_id, dtype=np.float64)
    elif isinstance(dtype, np.dtype):  # A column of pandas that holds an array.
        values = np.asarray(getattr(session_id, "values", session_id))
    elif hasattr(session_id, "null_count"):  # polars
        values = session_id.to_numpy()
    elif kind in ("i", "u"):  # pandas, which keeps the nulls beside the integers.
        is_null = np.asarray(getattr(session_id, "array", session_id).isna())
        return _native_with_nulls(_whole_numbers(session_id), is_null)
    elif kind is not None:  # Any other column of pandas.
        values = session_id.to_numpy(dtype=np.float64)
    else:  # Such as a tensor of torch.
        return session_flags(np.asarray(session_id))

    if _has_several_units(values):
        return session_flags(
            [attoseconds(one) if isinstance(one, _DATES) else one for one in values]
        )

    # Floats are what they are: nothing has rounded them here.
    flags = _native_session_flags(values, refuse_rounded=kind != "f")
    if flags is not None:
        return flags
    whole = _whole_numbers(session_id)
    if whole is None:
        return _native_session_flags(values)
    return _native_with_nulls(whole, np.isnan(np.asarray(values, dtype=np.float64)))


def _has_several_units(ids: Any) -> bool:
    """Tell whether equal times can have different counts: they are of two units."""
    if isinstance(ids, np.ndarray) and (ids.dtype.kind != "O" or ids.ndim != 1):
        return False
    if set(map(type, ids)).isdisjoint(_DATES):
        return False  # Only quicker than the line below, for a list of numbers.
    return len({one.dtype for one in ids if isinstance(one, _DATES)}) > 1


def _native_with_nulls(values: np.ndarray, is_null: np.ndarray) -> np.ndarray:
    """Return the flags where a null differs from its neighbors."""
    flags = _native_session_flags(values)
    flags |= is_null
    flags[1:] |= is_null[:-1]
    return flags


def _whole_numbers(ids: Any) -> np.ndarray | None:
    """Return a series of integers or dates as integers, which float64 may round.

    Takes one that numpy can make float64 of. A date is its count in its own unit,
    and ``NaT`` the lowest int64, as they are in float64. Where float64 has a NaN,
    the number here says nothing. ``None`` for a series of anything else.
    """
    dtype = getattr(ids, "dtype", None)
    kind = getattr(dtype, "kind", None)
    if kind in ("i", "u", "m", "M") and not isinstance(dtype, np.dtype):
        # pandas, with the missing ones beside the numbers or with a time zone.
        missing = np.iinfo(np.int64).min if kind in "mM" else 0
        wide = np.uint64 if kind == "u" else np.int64
        return getattr(ids, "array", ids).to_numpy(dtype=wide, na_value=missing)
    if isinstance(ids, (list, tuple)):
        return _whole_objects(ids)
    values = np.asarray(ids)
    if values.dtype.kind == "f" and hasattr(ids, "fill_null"):
        # polars or pyarrow: a null has made float64 of the integers.
        values = np.asarray(ids.fill_null(0))
    if values.dtype.kind == "O":
        return _whole_objects(values)
    if values.dtype.kind in "mM":
        return values.astype(np.int64)
    return values if values.dtype.kind in "iu" else None


def _whole_objects(ids: Any) -> np.ndarray | None:
    """Return Python or numpy integers and dates, as Python integers of any size."""
    whole = np.zeros(len(ids), dtype=object)
    for place, one in enumerate(ids):
        # A timedelta64 is a numpy integer, too.
        if isinstance(one, (np.datetime64, np.timedelta64)):
            whole[place] = int(one.astype(np.int64))
        elif isinstance(one, (int, np.integer)):
            whole[place] = int(one)
        elif one is not None:
            is_float = isinstance(one, (float, np.floating))
            if not is_float or one == one:  # Only a NaN is a missing one.
                return None
    return whole


__all__ = ["SessionExtrema", "session_flags"]
