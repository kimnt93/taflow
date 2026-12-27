"""Native-backed rolling pain index."""

from typing import Any
import numpy as np
from .._native import RollingPainIndex as _Native
from .._series import as_float64_series


class RollingPainIndex:
    """Mean causal percentage drawdown over a fixed price window.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, period: int = 14, *, keep_history: int | None = None) -> None:
        self._state = _Native(period, keep_history=keep_history)

    def append(self, value: float) -> "RollingPainIndex":
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "RollingPainIndex":
        self._state.extend(as_float64_series(values))
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "RollingPainIndex":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
