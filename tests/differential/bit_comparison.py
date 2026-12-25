"""Comparison of two results of one class: every bit, or a tolerance."""

from __future__ import annotations

from typing import Any

import numpy as np

# Every NaN counts as the same NaN: no caller sees its sign or payload, and
# the compiler gives no promise about them.
ONE_NAN = np.uint64(0x7FF8000000000000)


class Difference(AssertionError):
    """Two results that must be equal are not.

    A known failure accepts this error and no other, so a crash of a class is
    never taken for its known difference.
    """


def as_outputs(result: Any) -> tuple[np.ndarray, ...]:
    """Return the output arrays of one `compute()`."""
    arrays = result if isinstance(result, tuple) else (result,)
    return tuple(np.asarray(array) for array in arrays)


def _bits(array: np.ndarray) -> np.ndarray:
    if array.dtype != np.float64:
        return array
    bits = np.ascontiguousarray(array).view(np.uint64).reshape(array.shape)
    return np.where(np.isnan(array), ONE_NAN, bits)


def _missing(array: np.ndarray) -> np.ndarray:
    if array.dtype.kind == "f":
        return np.isnan(array)
    return np.zeros(array.shape, dtype=bool)


def _first(differs: np.ndarray, left: np.ndarray, right: np.ndarray) -> str:
    place = tuple(int(axis[0]) for axis in np.nonzero(differs))
    where = place[0] if len(place) == 1 else place
    return (
        f"{int(differs.sum())} of {differs.size}, first at {where}: "
        f"{left[place]} and {right[place]}"
    )


def _compare_pair(
    left: np.ndarray,
    right: np.ndarray,
    tolerance: tuple[float, float] | None,
) -> str | None:
    if tolerance is None and left.dtype != right.dtype:
        return f"dtype {left.dtype} and {right.dtype}"
    if left.shape != right.shape:
        return f"shape {left.shape} and {right.shape}"
    moved = _missing(left) != _missing(right)
    if moved.any():
        return f"NaN places differ: {_first(moved, left, right)}"
    if tolerance is None:
        differs = _bits(left) != _bits(right)
    else:
        rtol, atol = tolerance
        differs = ~np.isclose(left, right, rtol, atol, equal_nan=True)
    if differs.any():
        return f"values differ: {_first(differs, left, right)}"
    return None


def compare(
    left: tuple[np.ndarray, ...],
    right: tuple[np.ndarray, ...],
    tolerance: tuple[float, float] | None = None,
) -> str | None:
    """Return how two results differ, or None.

    Without a tolerance every bit counts, the sign of a zero included. With
    `(relative, absolute)` the right side is the reference.
    """
    if len(left) != len(right):
        return f"{len(left)} and {len(right)} output arrays"
    for place, pair in enumerate(zip(left, right)):
        difference = _compare_pair(*pair, tolerance)
        if difference:
            return f"output {place}: {difference}"
    return None
