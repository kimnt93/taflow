from typing import Any
import numpy as np
from .._native import QuartileBands as _Native
from .._series import as_float64_series


class QuartileBands:
    """Rolling 75th-percentile, median, and 25th-percentile bands.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, period: int = 20, *, keep_history: int | None = None) -> None:
        self._state = _Native(period, keep_history=keep_history)

    def append(self, price: float) -> "QuartileBands":
        self._state.append(float(price))
        return self

    def extend(self, prices: Any) -> "QuartileBands":
        self._state.extend(as_float64_series(prices))
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float] | None:
        return self._state.value

    def reset(self) -> "QuartileBands":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
