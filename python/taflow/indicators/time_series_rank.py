"""Canonical native-backed time-series-rank adapter."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import RollingRank as _Native
from .._series import as_float64_series


class TimeSeriesRank:
    """Rank of the latest value in its window, as a share of the window: ``ts_rank``.

    It is the number of values up to and including the latest one in size, over
    ``timeperiod``. Equal values take the highest of their ranks. Kakushadze names
    ``ts_rank(x, d)`` the rank in the past d days; the scale from ``1 / d`` to 1 and the
    rule for equal values are choices of this class. ``RollingRank`` is the same.

    Input: one chronological series. ``timeperiod`` defaults to 14 and must be
    positive. Output: NaN on the first ``timeperiod - 1`` bars.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        timeperiod: int = 14,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(int(timeperiod), keep_history=keep_history)

    def append(self, input: float) -> "TimeSeriesRank":
        self._state.append(float(input))
        return self

    def extend(self, input: Any) -> "TimeSeriesRank":
        values = as_float64_series(input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "TimeSeriesRank":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return adapter_length(self)
