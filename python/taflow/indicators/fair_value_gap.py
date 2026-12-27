"""Canonical causal fair-value-gap adapter."""

from typing import Any

import numpy as np

from .._native import FairValueGapOperator as _Native
from .._series import as_float64_series


class FairValueGap:
    """Detect causal fair-value gaps and subsequent mitigation events.

    A gap up is a low above the high of two bars back, with a rising bar between the
    two; a gap down is the reverse. So the first signal can come on the third bar, and
    a shorter series gives only NaN.

    Parameters
    ----------
    max_zones : int, optional
        Most open gaps to keep, at least 1: a new gap takes the place of the oldest,
        which then has no mitigation event. ``None``, the default, keeps every gap
        until the price fills it, so memory and the time of a bar can grow with the
        series.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.
    """

    def __init__(
        self,
        *,
        max_zones: int | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty detector; see the class for ``max_zones``."""
        self._state = _Native(max_zones, keep_history=keep_history)

    def append(self, _open: float, high: float, low: float, close: float) -> "FairValueGap":
        self._state.append(float(_open), float(high), float(low), float(close))
        return self

    def extend(self, _open: Any, high: Any, low: Any, close: Any) -> "FairValueGap":
        values = tuple(as_float64_series(series) for series in (_open, high, low, close))
        if len({len(series) for series in values}) != 1:
            raise ValueError("_open, high, low, and close must have equal lengths")
        self._state.extend(*values)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float, float] | None:
        return self._state.value

    def reset(self) -> "FairValueGap":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
