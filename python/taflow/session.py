"""Session-boundary helper compatibility surface."""

from typing import Any

import numpy as np

from ._native import session_flags_array as _native_session_flags
from .indicators.session_extrema import SessionExtrema


def session_flags(session_id: Any) -> np.ndarray:
    """Return true at the first bar and whenever the session identifier changes.

    Integers are compared exactly, also those above 2**53, which float64 rounds. A
    missing identifier (``None``, a NaN, or a null in a pandas or polars column of
    64-bit integers) differs from every other one and from another missing one.
    Everything else is compared as float64: numbers as text, integers in a list with
    floats, and integers beside a missing one in any other container, such as a pandas
    category or a pyarrow array.
    """
    if isinstance(session_id, (np.ndarray, list, tuple)):
        return _native_session_flags(session_id)
    dtype = getattr(session_id, "dtype", None)
    if dtype is None:  # A range, a memoryview, an array of pyarrow, ...
        values = np.asarray(session_id)
        if values.dtype.kind not in "iu":
            values = np.asarray(session_id, dtype=np.float64)
        return _native_session_flags(values)
    if isinstance(dtype, np.dtype):  # numpy, or a column of pandas that holds an array.
        return _native_session_flags(np.asarray(getattr(session_id, "values", session_id)))
    if hasattr(session_id, "null_count"):  # polars
        values = session_id.to_numpy()
        if values.dtype.kind != "f" or not session_id.null_count():
            return _native_session_flags(values)
        # The nulls made float64 of it, and that rounds large integers.
        flags = _native_session_flags(values, refuse_rounded=True)
        if flags is not None:
            return flags
        values = session_id.fill_null(0).to_numpy()
        return _native_with_nulls(values, session_id.is_null().to_numpy())
    kind = getattr(dtype, "kind", None)
    if kind in ("i", "u") and getattr(dtype, "itemsize", 8) == 8:
        # pandas, which keeps the nulls beside the integers.
        column = getattr(session_id, "array", session_id)
        wide = np.int64 if kind == "i" else np.uint64
        values = column.to_numpy(dtype=wide, na_value=0)
        return _native_with_nulls(values, np.asarray(column.isna()))
    if kind is not None:
        return _native_session_flags(session_id.to_numpy(dtype=np.float64))
    return session_flags(np.asarray(session_id))  # Such as a tensor of torch.


def _native_with_nulls(values: np.ndarray, is_null: np.ndarray) -> np.ndarray:
    """Return the flags where a null differs from its neighbors."""
    flags = _native_session_flags(values)
    flags |= is_null
    flags[1:] |= is_null[:-1]
    return flags


__all__ = ["SessionExtrema", "session_flags"]
