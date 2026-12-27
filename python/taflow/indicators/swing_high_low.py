"""Native-backed causal swing-confirmation adapter."""

from typing import Any

import numpy as np

from .._native import SwingHighLowOperator as _Native
from .._series import as_float64_series


class SwingHighLow:
    """Swing highs and lows, on the bar that confirms them.

    A bar is a swing high when no bar within ``swing_length`` on either side has a
    higher high, and a swing low when none has a lower low. Equal prices count. A bar
    that is both is neither. It is confirmed ``swing_length`` bars later, so no result
    uses a later bar.

    Inputs, in this order: ``high`` and ``low``, of equal length. ``swing_length``
    defaults to 5 and must be positive. ``compute`` returns three arrays:

    1. kind: 1 for a high, -1 for a low, NaN on a bar that confirms no swing;
    2. price of that swing, or NaN;
    3. bars since the last confirmation, NaN before the first one.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        swing_length: int = 5,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(int(swing_length), keep_history=keep_history)

    def append(self, high: float, low: float) -> "SwingHighLow":
        """Append one high/low bar and return this adapter."""
        self._state.append(float(high), float(low))
        return self

    def extend(self, high: Any, low: Any) -> "SwingHighLow":
        """Append equal-length high and low histories."""
        arrays = as_float64_series(high), as_float64_series(low)
        if len(arrays[0]) != len(arrays[1]):
            raise ValueError("high and low must have equal lengths")
        self._state.extend(*arrays)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """Return aligned swing-high, swing-low, and bars-since arrays."""
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float] | None:
        """Return the latest swing tuple, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "SwingHighLow":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed bars."""
        return len(self._state)


__all__ = ["SwingHighLow"]
