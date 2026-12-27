"""Native-backed rolling gain/loss ratio."""

from typing import Any
import numpy as np
from .._native import RollingGainLossRatio as _Native
from .._series import as_float64_series


class RollingGainLossRatio:
    """Rolling sum of positive inputs divided by absolute negative inputs.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, period: int = 14, *, keep_history: int | None = None) -> None:
        self._state = _Native(period, keep_history=keep_history)

    def append(self, value: float) -> "RollingGainLossRatio":
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "RollingGainLossRatio":
        self._state.extend(as_float64_series(values))
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "RollingGainLossRatio":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
