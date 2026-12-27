"""Canonical native-backed Ichimoku adapter."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import IchimokuOperator as _Native
from .._series import as_float64_series


class Ichimoku:
    """Causal Ichimoku Kinko Hyo over required high, low, and close series.
    tenkan, kijun, and senkou are rolling midpoint periods.

    ``compute`` returns five arrays: the conversion line, the base line, the leading
    spans A and B, and the close. Each stands on the bar whose prices it is made of.
    A chart draws the leading spans ``kijun`` bars ahead and the close ``kijun`` bars
    back; here nothing is moved, so no result uses a later bar.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        tenkan: int = 9,
        kijun: int = 26,
        senkou: int = 52,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(
            int(tenkan),
            int(kijun),
            int(senkou),
            keep_history=keep_history,
        )

    def append(self, high: float, low: float, close: float) -> "Ichimoku":
        self._state.append(float(high), float(low), float(close))
        return self

    def extend(self, high: Any, low: Any, close: Any) -> "Ichimoku":
        high_values = as_float64_series(high)
        low_values = as_float64_series(low)
        close_values = as_float64_series(close)
        if not (high_values.shape == low_values.shape == close_values.shape):
            raise ValueError("high, low, and close must have equal lengths")
        self._state.extend(high_values, low_values, close_values)
        return self

    def compute(
        self,
    ) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float, float, float] | None:
        return self._state.value

    def reset(self) -> "Ichimoku":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return adapter_length(self)
