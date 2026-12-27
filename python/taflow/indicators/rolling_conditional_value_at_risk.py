"""Public adapter for the native RollingConditionalValueAtRisk state."""

from typing import Any

import numpy as np

from .._native import RollingConditionalValueAtRisk as _Native
from .._series import as_float64_series


class RollingConditionalValueAtRisk:
    """Estimate mean loss beyond a rolling empirical quantile.

    Rust owns the rolling window, arithmetic, warm-up, and aligned output
    history. This rolling series maps to Wickra ``ConditionalValueAtRisk`` 0.9.9; TA-Lib
    has no direct equivalent.

    Args:
        values: Chronological return or profit/loss series.
        timeperiod: Rolling window length. Defaults to 14.
        confidence: Tail confidence in the open interval ``(0, 1)``. Defaults to 0.95.

    Raises:
        ValueError: If the window or another configuration value is invalid.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        timeperiod: int = 14,
        confidence: float = 0.95,
        *,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty configured native state.
        """
        self._state = _Native(
            int(timeperiod),
            float(confidence),
            keep_history=keep_history,
        )

    def append(self, value: float) -> "RollingConditionalValueAtRisk":
        """Append one observation and return this instance."""
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "RollingConditionalValueAtRisk":
        """Append a chronological series and return this instance."""
        self._state.extend(as_float64_series(values))
        return self

    @property
    def value(self) -> float | None:
        """Return the latest result, or ``None`` where the history has ``NaN``.

        That is during warm-up, and after an observation that is not finite.
        """
        return self._state.value

    def compute(self) -> np.ndarray:
        """Return aligned results, including warm-up ``NaN`` positions."""
        return self._state.compute()

    def reset(self) -> "RollingConditionalValueAtRisk":
        """Restore fresh-state behavior and return this instance."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of observations processed by Rust."""
        return len(self._state)


__all__ = ["RollingConditionalValueAtRisk"]
