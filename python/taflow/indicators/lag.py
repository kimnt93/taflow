"""Persistent causal lag indicator."""

from typing import Any

import numpy as np

from .._native import Lag as _NativeLag
from .._series import as_float64_series


class Lag:
    """Return the value from ``timeperiod`` bars earlier using Rust state.

    Supply the chronological ``_input`` series through ``extend``.
    ``timeperiod`` defaults to 1 and must be positive. The first
    ``timeperiod`` history positions are ``NaN``. Correctness maps to pandas
    ``Series.shift``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, timeperiod: int = 1, *, keep_history: int | None = None) -> None:
        self._state = _NativeLag(timeperiod, keep_history=keep_history)

    def append(self, _input: float) -> "Lag":
        """Append one observation and return this indicator."""
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "Lag":
        """Append chronological observations and return this indicator."""
        self._state.extend(as_float64_series(_input))
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned history, including ``NaN`` warm-up."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest delayed value, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "Lag":
        """Restore fresh native state and return this indicator."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed observations."""
        return len(self._state)
