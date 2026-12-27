"""Native-backed causal rolling-rank adapter."""

from typing import Any

import numpy as np

from .._native import RollingRank as _Native
from .._adapter_protocol import adapter_length
from .._series import as_float64_series


class RollingRank:
    """Rank of the latest value in its window, as a share of the window.

    It is the number of values up to and including the latest one in size, over
    ``timeperiod``: ``1 / timeperiod`` for the smallest, 1 for the largest. Equal values
    take the highest of their ranks. That is ``rolling(n).rank(method="max", pct=True)``
    of pandas; its default ``method="average"`` gives them the mean rank.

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

    def append(self, _input: float) -> "RollingRank":
        """Append one observation and return this adapter."""
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "RollingRank":
        """Append a chronological observation series and return this adapter."""
        values = as_float64_series(_input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned trailing-rank history."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest rank, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "RollingRank":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed observations."""
        return adapter_length(self)


__all__ = ["RollingRank"]
