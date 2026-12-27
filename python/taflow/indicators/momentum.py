"""Persistent Momentum adapter."""

from typing import Any

import numpy as np

from .._native import Momentum as _NativeMomentum
from .._series import as_float64_series


class Momentum:
    """Compute the causal difference from ``timeperiod`` bars earlier.

    ``values`` is required; supply the series through ``extend`` after construction. ``timeperiod`` defaults to 14 and must be positive. The first
    ``timeperiod`` aligned outputs are NaN. This maps to TA-Lib ``MOM``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        timeperiod: int = 14,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _NativeMomentum(timeperiod, keep_history=keep_history)

    def append(self, value: float) -> "Momentum":
        """Append one chronological value and return this indicator."""
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "Momentum":
        """Append a chronological series and return this indicator."""
        self._state.extend(as_float64_series(values))
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned float64 history with NaN warm-up."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest momentum, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "Momentum":
        """Restore fresh native state, clear history, and return this indicator."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed values."""
        return len(self._state)
