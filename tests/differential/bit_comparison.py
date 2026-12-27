"""Comparison of two results of one class: every bit, or a tolerance."""

from __future__ import annotations

from collections.abc import Sequence
from typing import Any, NamedTuple

import numpy as np

# Every NaN counts as the same NaN: no caller sees its sign or payload, and
# the compiler gives no promise about them.
ONE_NAN = np.uint64(0x7FF8000000000000)


# What a value that differs is for the pin of a known failure: an exact thing,
# or the step of a logarithmic scale on which a computed number lies.
NONE, REFUSED, NAN, INFINITE, INTEGER, COPY, STEP = range(7)
STEPS = 10_000
# Without it, 1 would lie between two steps, and its rounding would decide.
OFFSET = 0.37
# The relative one, and the absolute one of all bars or of each.
Tolerance = tuple[float, float | np.ndarray]


class Part(NamedTuple):
    """One output in which two results differ, and all its bars that do."""

    place: str
    text: str
    # The bar, and the column of an output that has some, of each difference.
    bars: np.ndarray = np.empty((0, 1), dtype=np.int64)
    # One row for each of them: what the value is, and which one.
    left: np.ndarray = np.empty((0, 2), dtype=np.int64)
    right: np.ndarray = np.empty((0, 2), dtype=np.int64)

    def __str__(self) -> str:
        return f"{self.place}: {self.text}" if self.place else self.text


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


def to_codes(array: np.ndarray, inputs: Sequence[np.ndarray]) -> np.ndarray:
    """Describe values so that another processor describes them the same.

    A computed number may end in another last bit there, so only its size
    counts, in steps of a ten-thousandth. A zero and a copy of an input have
    no rounding, so every bit counts.
    """
    codes = np.empty((array.size, 2), dtype=np.int64)
    if array.dtype.kind != "f":
        codes[:, 0] = INTEGER
        codes[:, 1] = array
        return codes
    bits = np.ascontiguousarray(array, np.float64).view(np.int64)
    copied = array == 0.0
    for values in inputs:
        if values.dtype.kind == "f":
            copied |= np.isin(array, values)
    with np.errstate(divide="ignore", invalid="ignore"):
        steps = np.floor(np.log(np.abs(array)) * STEPS + OFFSET)
    # Even above zero and odd below it.
    signed = 2.0 * steps + np.signbit(array)
    missing, infinite = np.isnan(array), np.isinf(array)
    kinds = [missing, infinite, copied]
    codes[:, 0] = np.select(kinds, [NAN, INFINITE, COPY], STEP)
    signed[missing | infinite | copied] = 0.0
    numbers = [np.zeros_like(bits), np.signbit(array), bits]
    codes[:, 1] = np.select(kinds, numbers, signed.astype(np.int64))
    return codes


def _compare_pair(
    place: str,
    left: np.ndarray,
    right: np.ndarray,
    tolerance: Tolerance | None,
    inputs: Sequence[np.ndarray],
) -> Part | None:
    if tolerance is None and left.dtype != right.dtype:
        return Part(place, f"dtype {left.dtype} and {right.dtype}")
    if left.shape != right.shape:
        return Part(place, f"shape {left.shape} and {right.shape}")
    moved = _missing(left) != _missing(right)
    if tolerance is None:
        differs = _bits(left) != _bits(right)
    else:
        rtol, atol = tolerance
        differs = ~np.isclose(left, right, rtol, atol, equal_nan=True)
    if not differs.any():
        return None
    if moved.any():
        text = f"NaN places differ: {_first(moved, left, right)}"
    else:
        text = f"values differ: {_first(differs, left, right)}"
    return Part(
        place,
        text,
        np.argwhere(differs),
        to_codes(left[differs], inputs),
        to_codes(right[differs], inputs),
    )


def compare(
    left: tuple[np.ndarray, ...],
    right: tuple[np.ndarray, ...],
    tolerances: Sequence[Tolerance] | None = None,
    inputs: Sequence[np.ndarray] = (),
    where: str = "",
) -> list[Part]:
    """Return every output in which two results differ.

    Without tolerances every bit counts, the sign of a zero included. With
    `(relative, absolute)` for each output the right side is the reference.
    `inputs` are the series that the results come from, and `where` says which
    result it is.
    """
    found = []
    if len(left) != len(right):
        found.append(
            Part(where, f"{len(left)} and {len(right)} output arrays")
        )
    for number, pair in enumerate(zip(left, right)):
        place = f"{where} output {number}".strip()
        tolerance = tolerances[number] if tolerances else None
        part = _compare_pair(place, *pair, tolerance, inputs)
        if part:
            found.append(part)
    return found
