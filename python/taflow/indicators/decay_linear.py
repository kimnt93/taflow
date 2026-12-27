"""Canonical native-backed linear-decay adapter."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import WeightedMovingAverage as _Native
from .._series import as_float64_series


class DecayLinear:
    """WorldQuant linear-decay weighted moving average.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        timeperiod: int = 30,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(int(timeperiod), keep_history=keep_history)

    def append(self, input: float) -> "DecayLinear":
        self._state.append(float(input))
        return self

    def extend(self, input: Any) -> "DecayLinear":
        values = as_float64_series(input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "DecayLinear":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return adapter_length(self)
