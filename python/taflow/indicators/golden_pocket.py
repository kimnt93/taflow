from typing import Any

import numpy as np

from .._native import GoldenPocket as _Native
from .._series import as_float64_series


class GoldenPocket:
    """Track the 61.8%-65.0% golden pocket of the latest swing leg.

    Rust owns the persistent extrema, level arithmetic, warm-up, history, and
    processed-bar count. Required input order is high then low. The 3 output
    arrays are ordered as the price-sorted lower edge, midpoint, and upper edge
    of the retracement band. They are NaN until two alternating pivots confirm
    a leg; sorting keeps the output contract identical for rising and falling legs.
    append, extend, and reset are fluent. The external mapping is Wickra 0.9.9
    GoldenPocket; TA-Lib has no equivalent chart-level function. TAFlow emits
    causal levels at each bar rather than a mutable chart annotation object.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, *, keep_history: int | None = None) -> None:
        """Initialize an empty configured native state.

        Empty aligned series create fresh streaming state. Differing lengths
        raise ValueError before native state is mutated.
        """
        self._state = _Native(keep_history=keep_history)

    def append(self, high: float, low: float) -> "GoldenPocket":
        """Append one high/low observation and return this adapter."""
        self._state.append(float(high), float(low))
        return self

    def extend(self, high: Any, low: Any) -> "GoldenPocket":
        """Append aligned high and low histories and return this adapter."""
        high_series = as_float64_series(high)
        low_series = as_float64_series(low)
        if len(high_series) != len(low_series):
            raise ValueError("high and low inputs must have equal lengths")
        self._state.extend(high_series, low_series)
        return self

    @property
    def value(self) -> tuple[float, float, float] | None:
        """Return the latest ordered native levels, or None during warm-up."""
        return self._state.value

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """Return the 3 aligned native output histories in documented order."""
        return self._state.compute()

    def reset(self) -> "GoldenPocket":
        """Restore fresh native state without reallocating and return self."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the processed-bar count delegated to native state."""
        return len(self._state)
