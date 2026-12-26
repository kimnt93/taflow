"""Session-boundary helper compatibility surface."""

from typing import Any

import numpy as np

from ._native import session_flags_array as _native_session_flags
from .indicators.session_extrema import SessionExtrema


def _as_session_ids(session_id: Any) -> np.ndarray:
    """Return the identifiers as int64 or uint64 if they are integers.

    All others are float64. numpy has no integer type for a list that needs both
    of these, or more than 64 bits: such integers get a number for each value.
    """
    values = np.asarray(session_id)
    if values is session_id and values.dtype == np.float64:
        return values
    if values.dtype.kind in "iu":
        wide = np.int64 if values.dtype.kind == "i" else np.uint64
        return np.asarray(values, dtype=wide, order="C")
    is_rounded = values.dtype.kind == "f" and isinstance(session_id, (list, tuple))
    if values.ndim == 1 and (values.dtype.kind == "O" or is_rounded):
        items = session_id if is_rounded else values
        if len(items) and all(map(_is_integer, items)):
            exact = np.asarray(items, dtype=object)
            return np.unique(exact, return_inverse=True)[1].astype(np.int64)
    return np.asarray(session_id, dtype=np.float64)


def _is_integer(value: object) -> bool:
    return isinstance(value, (int, np.integer)) and not isinstance(value, bool)


def session_flags(session_id: Any) -> np.ndarray:
    """Return true at the first bar and whenever the session identifier changes.

    Integers are compared exactly, whatever their size. Everything else, booleans
    and numbers as text included, is compared as float64; a NaN differs from every
    other identifier and from another NaN.
    """
    return _native_session_flags(_as_session_ids(session_id))


__all__ = ["SessionExtrema", "session_flags"]
