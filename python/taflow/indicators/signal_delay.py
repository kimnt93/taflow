"""Native-backed causal signal-delay adapter."""

from typing import Any

import numpy as np

from .._native import SignalDelayOperator as _Native
from .._series import as_float64_series


class SignalDelay:
    """Delay a scalar series by a fixed number of bars.

    ``_input`` is the required chronological series and may be empty for a
    fresh stream. ``timeperiod`` defaults to 1 and must be positive. Rust owns
    the bounded delay queue and NaN warm-up; ``compute`` returns one aligned
    float array, ``value`` is the latest scalar or ``None`` during warm-up, and
    lifecycle mutators return ``self``. The oracle is pandas ``Series.shift``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, timeperiod: int = 1, *, keep_history: int | None = None) -> None:
        self._state = _Native(int(timeperiod), keep_history=keep_history)

    def append(self, _input: float) -> "SignalDelay":
        """Append one observation and return this adapter."""
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "SignalDelay":
        """Append a chronological observation series and return this adapter."""
        values = as_float64_series(_input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned delayed history."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest delayed value, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "SignalDelay":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed observations."""
        return len(self._state)


__all__ = ["SignalDelay"]
