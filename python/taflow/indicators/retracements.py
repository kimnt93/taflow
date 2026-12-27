"""Native-backed causal swing retracement adapter."""

from typing import Any

import numpy as np

from .._adapter_protocol import adapter_length
from .._native import RetracementsOperator as _Native
from .._series import as_float64_series


class Retracements:
    """How far the close has gone back over the last swing leg, in percent.

    A leg runs between the last confirmed swing and the last confirmed one of the
    other kind. A bar is a swing high when no bar within ``swing_length`` has a higher
    high, and it is confirmed ``swing_length`` bars later; a swing low likewise.

    Inputs, in this order: ``high``, ``low``, ``close``, of equal length.
    ``swing_length`` defaults to 5. ``compute`` returns three arrays, NaN until there is
    a swing of each kind:

    1. direction: 1 when the last swing is a high, -1 when it is a low;
    2. retracement: 0 at the last swing or beyond it, 100 at the start of the leg, and
       more past it;
    3. deepest retracement since that swing was confirmed.

    A second swing of the same kind starts a new leg from the same other end.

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

    def append(self, high: float, low: float, close: float) -> "Retracements":
        """Append one OHLC bar and return this adapter."""
        self._state.append(float(high), float(low), float(close))
        return self

    def extend(self, high: Any, low: Any, close: Any) -> "Retracements":
        """Append equal-length high, low, and close histories."""
        arrays = tuple(as_float64_series(series) for series in (high, low, close))
        if len({len(array) for array in arrays}) != 1:
            raise ValueError("high, low, and close must have equal lengths")
        self._state.extend(*arrays)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """Return aligned retracement, extension, and direction arrays."""
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float] | None:
        """Return the latest retracement tuple, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "Retracements":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed bars."""
        return adapter_length(self)


__all__ = ["Retracements"]
