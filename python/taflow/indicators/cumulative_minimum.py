"""Persistent cumulative minimum indicator."""

from typing import Any

import numpy as np

from .._native import CumulativeMinimum as _NativeCumulativeMinimum
from .._series import as_float64_series


class CumulativeMinimum:
    """Compute the cumulative minimum in persistent Rust state.

    Supply the chronological numeric ``_input`` series through ``extend``. There is no warm-up.
    A NaN gives NaN on its own bar and is left out after it. Correctness maps to the
    Polars ``Series.cum_min`` expression.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, *, keep_history: int | None = None) -> None:
        self._state = _NativeCumulativeMinimum(keep_history=keep_history)

    def append(self, _input: float) -> "CumulativeMinimum":
        """Append one observation and return this indicator."""
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "CumulativeMinimum":
        """Append chronological observations and return this indicator."""
        self._state.extend(as_float64_series(_input))
        return self

    def compute(self) -> np.ndarray:
        """Return the complete aligned ``float64`` history."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest result, or ``None`` before the first value."""
        return self._state.value

    def reset(self) -> "CumulativeMinimum":
        """Restore fresh native state and return this indicator."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed observations."""
        return len(self._state)
