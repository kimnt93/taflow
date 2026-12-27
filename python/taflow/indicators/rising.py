"""Native-backed causal rising-signal adapter."""

from typing import Any

import numpy as np

from .._native import RisingOperator as _Native
from .._series import as_float64_series


class Rising:
    """Emit one when a value is above the one ``timeperiod`` bars back.

    Only these two values are compared, not the ones between them. That is
    ``increasing`` of pandas-ta-classic with ``strict=False``. ``ta.rising`` of Pine is
    stricter: there the value must be above each of the last ``length`` values. With
    the default ``timeperiod`` of 1 both are the same. 10, 14, 11, 12 with a
    ``timeperiod`` of 3 give 1 here, and false in Pine.

    Input: one chronological series. Output: 1 or 0 as a float, NaN on the first
    ``timeperiod`` bars. ``timeperiod`` must be positive.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, timeperiod: int = 1, *, keep_history: int | None = None) -> None:
        self._state = _Native(int(timeperiod), keep_history=keep_history)

    def append(self, _input: float) -> "Rising":
        """Append one observation and return this adapter."""
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "Rising":
        """Append a chronological observation series and return this adapter."""
        values = as_float64_series(_input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned rising flags."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest flag, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "Rising":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed observations."""
        return len(self._state)


__all__ = ["Rising"]
