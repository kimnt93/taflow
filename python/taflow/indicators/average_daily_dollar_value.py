"""Average daily dollar value traded."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import AverageDailyDollarValueOperator as _Native
from .._series import as_float64_series


class AverageDailyDollarValue:
    """Rolling simple average of aligned ``close * volume`` values.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        timeperiod: int = 20,
        *,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty configured native state.
        """
        self._state = _Native(timeperiod, keep_history=keep_history)

    def append(self, close: float, volume: float) -> "AverageDailyDollarValue":
        """Append one bar and return this adapter."""
        self._state.append(float(close), float(volume))
        return self

    def extend(self, close: Any, volume: Any) -> "AverageDailyDollarValue":
        """Append aligned close and volume histories and return this adapter."""
        close_array = as_float64_series(close)
        volume_array = as_float64_series(volume)
        if close_array.shape != volume_array.shape:
            raise ValueError("close and volume must have equal lengths")
        self._state.extend(close_array, volume_array)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned rolling average history."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest result or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "AverageDailyDollarValue":
        """Reset native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed bars."""
        return adapter_length(self)
