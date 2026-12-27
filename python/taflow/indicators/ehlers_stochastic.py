"""Public adapter for native Ehlers Stochastic."""

from typing import Any
import numpy as np
from .._native import EhlersStochastic as _Native
from .._series import as_float64_series


class EhlersStochastic:
    """Normalize a roofing-filtered price into a smoothed ``[-1, 1]`` range.

    Rust applies the standard 10/48 Roofing Filter, computes stochastic
    position over ``period`` filtered bars, and averages two raw oscillator
    values. Warm-up is represented by ``NaN``. It maps to Wickra
    ``EhlersStochastic``.

    Args:
        values: Chronological price history.
        period: Positive stochastic lookback, default 10.

    Raises:
        ValueError: If ``period`` is zero.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, period: int = 10, *, keep_history: int | None = None) -> None:
        """Initialize an empty configured native state.
        """
        self._state = _Native(period, keep_history=keep_history)

    def append(self, value: float) -> "EhlersStochastic":
        """Append one price and return this adapter."""
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "EhlersStochastic":
        """Append one converted float64 history and return this adapter."""
        self._state.extend(as_float64_series(values))
        return self

    @property
    def value(self) -> float | None:
        """Return the latest oscillator, or ``None`` during warm-up."""
        return self._state.value

    def compute(self) -> np.ndarray:
        """Return aligned oscillator output with warm-up ``NaN`` values."""
        return self._state.compute()

    def reset(self) -> "EhlersStochastic":
        """Reset native filter and oscillator state, then return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the processed-bar count delegated to native state."""
        return len(self._state)
