"""Canonical native-backed liquidity adapter."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import LiquidityOperator as _Native
from .._series import as_float64_series


class Liquidity:
    """Causal liquidity-pool clustering over required high and low series.
    swing_length confirms swings and range_percent controls price clustering.
    Outputs are liquidity, level, swept with NaN before an event.

    A swing joins the nearest group of its kind that is within ``range_percent`` of the
    price of the group, 0.01 for 1 %. The price of a group is its highest high, or its
    lowest low. ``liquidity`` is 1 or -1 on the bar that adds a swing to a group and so
    makes or widens a pool of highs or lows. ``swept`` is 1 or -1 on the bar that reaches
    the price of a pool.

    Both can happen on one bar, and there is one ``level``: it is then that of the pool
    that is swept, not of the new one.

    A pool of two or more swings is kept until the price reaches it, and a level with
    one swing until ``reset``. Their number has no limit, so memory and the time of a
    bar can grow with the series.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self, swing_length: int = 50, range_percent: float = 0.01,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(
            int(swing_length),
            float(range_percent),
            keep_history=keep_history,
        )

    def append(self, high: float, low: float) -> "Liquidity":
        self._state.append(float(high), float(low))
        return self

    def extend(self, high: Any, low: Any) -> "Liquidity":
        high_values = as_float64_series(high)
        low_values = as_float64_series(low)
        if high_values.shape != low_values.shape:
            raise ValueError("high and low must have equal lengths")
        self._state.extend(high_values, low_values)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float] | None:
        return self._state.value

    def reset(self) -> "Liquidity":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return adapter_length(self)
