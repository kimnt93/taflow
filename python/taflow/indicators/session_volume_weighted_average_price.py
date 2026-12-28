from datetime import date
from typing import Any
import numpy as np
from .._native import SessionVolumeWeightedAveragePrice as _Native
from .._series import as_float64_series
from .._timestamps import as_timestamp, as_timestamp_series


class SessionVolumeWeightedAveragePrice:
    """Session-reset typical-price VWAP; Wickra alias is ``SessionVwap``.

    ``timestamp`` is an integer of Unix nanoseconds, or a date of any unit, which is
    converted exactly.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        utc_offset_minutes: int = 0,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(utc_offset_minutes, keep_history=keep_history)

    def append(
        self,
        open: float,
        high: float,
        low: float,
        close: float,
        volume: float,
        timestamp: int | np.datetime64 | date,
    ) -> "SessionVolumeWeightedAveragePrice":
        self._state.append(
            float(open),
            float(high),
            float(low),
            float(close),
            float(volume),
            timestamp if type(timestamp) is int else as_timestamp(timestamp),
        )
        return self

    def extend(
        self, open: Any, high: Any, low: Any, close: Any, volume: Any, timestamp: Any
    ) -> "SessionVolumeWeightedAveragePrice":
        a = tuple(as_float64_series(x) for x in (open, high, low, close, volume)) + (
            as_timestamp_series(timestamp),
        )
        if len({len(x) for x in a}) != 1:
            raise ValueError("OHLCV and timestamp must have equal lengths")
        self._state.extend(*a)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "SessionVolumeWeightedAveragePrice":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
