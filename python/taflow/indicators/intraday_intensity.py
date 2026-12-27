from typing import Any
import numpy as np
from .._native import IntradayIntensity as _Native
from .._series import as_float64_series


class IntradayIntensity:
    """Within-bar buying/selling pressure weighted by volume.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, *, keep_history: int | None = None) -> None:
        self._state = _Native(keep_history=keep_history)

    def append(
        self, high: float, low: float, close: float, volume: float
    ) -> "IntradayIntensity":
        self._state.append(float(high), float(low), float(close), float(volume))
        return self

    def extend(
        self, high: Any, low: Any, close: Any, volume: Any
    ) -> "IntradayIntensity":
        a = tuple(as_float64_series(x) for x in (high, low, close, volume))
        if len({len(x) for x in a}) != 1:
            raise ValueError("OHLCV inputs must have equal lengths")
        self._state.extend(*a)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "IntradayIntensity":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
