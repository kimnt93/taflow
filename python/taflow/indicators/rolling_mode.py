"""Native-backed causal rolling-mode adapter."""

from typing import Any

import numpy as np

from .._native import RollingMode as _Native
from .._adapter_protocol import adapter_length
from .._series import as_float64_series


class RollingMode:
    """Return the most frequent value in a trailing window.

    ``_input`` is the required chronological series and may be empty for a
    fresh stream. ``timeperiod`` defaults to 14 and must be positive. The
    native state emits NaN until the window is full. Of values that are equally frequent it takes
    the one that comes first in the window; ``ta.mode`` of Pine takes the smallest. ``compute`` returns one aligned float
    array; lifecycle mutators return ``self`` and ``value`` is the latest
    scalar or ``None``. The independent oracle is pandas rolling/value-counts.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        timeperiod: int = 14,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(int(timeperiod), keep_history=keep_history)

    def append(self, _input: float) -> "RollingMode":
        """Append one observation and return this adapter."""
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "RollingMode":
        """Append a chronological observation series and return this adapter."""
        values = as_float64_series(_input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned trailing-mode history."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest mode, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "RollingMode":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed observations."""
        return adapter_length(self)


__all__ = ["RollingMode"]
