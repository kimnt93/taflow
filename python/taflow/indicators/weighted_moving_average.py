"""Canonical native-backed Weighted Moving Average adapter."""

from typing import Any
import numpy as np
from .._native import WeightedMovingAverage as _NativeWeightedMovingAverage
from .._series import as_float64_series


class WeightedMovingAverage:
    """Compute linearly weighted MA from required ``values`` in Rust.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        timeperiod: int = 30,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _NativeWeightedMovingAverage(
            timeperiod,
            keep_history=keep_history,
        )

    def append(self, value: float) -> "WeightedMovingAverage":
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "WeightedMovingAverage":
        self._state.extend(as_float64_series(values))
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "WeightedMovingAverage":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)


__all__ = ["WeightedMovingAverage"]
