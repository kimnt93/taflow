"""Native-backed rolling Kendall rank correlation."""

from typing import Any
import numpy as np
from .._native import RollingKendallRankCorrelation as _Native
from .._series import as_float64_series


class RollingKendallRankCorrelation:
    """Rolling concordance-minus-discordance statistic for paired series.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, period: int = 20, *, keep_history: int | None = None) -> None:
        self._state = _Native(period, keep_history=keep_history)

    def append(self, x: float, y: float) -> "RollingKendallRankCorrelation":
        self._state.append(float(x), float(y))
        return self

    def extend(self, x: Any, y: Any) -> "RollingKendallRankCorrelation":
        a, b = as_float64_series(x), as_float64_series(y)
        if len(a) != len(b):
            raise ValueError("x and y must have equal lengths")
        self._state.extend(a, b)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "RollingKendallRankCorrelation":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
