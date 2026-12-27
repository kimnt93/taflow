from typing import Any

import numpy as np

from .._native import AutomaticFibonacci as _Native
from .._series import as_float64_series


class AutomaticFibonacci:
    """Retrace the largest of the five most recent confirmed swing legs.

    Rust owns the bounded pivot state, level arithmetic, warm-up, history, and
    processed-bar count. Required input order is high then low. The seven output
    arrays are ordered as 0.0%, 23.6%, 38.2%, 50.0%, 61.8%, 78.6%, and 100.0%
    from the dominant leg's end back to its start. They are NaN until two
    alternating pivots confirm a complete leg.
    append, extend, and reset are fluent. The external mapping is Wickra 0.9.9
    AutoFib; TA-Lib has no equivalent chart-level function. TAFlow emits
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

    def append(self, high: float, low: float) -> "AutomaticFibonacci":
        """Append one high/low observation and return this adapter."""
        self._state.append(float(high), float(low))
        return self

    def extend(self, high: Any, low: Any) -> "AutomaticFibonacci":
        """Append aligned high and low histories and return this adapter."""
        high_series = as_float64_series(high)
        low_series = as_float64_series(low)
        if len(high_series) != len(low_series):
            raise ValueError("high and low inputs must have equal lengths")
        self._state.extend(high_series, low_series)
        return self

    @property
    def value(self) -> tuple[float, float, float, float, float, float, float] | None:
        """Return the latest ordered native levels, or None during warm-up."""
        return self._state.value

    def compute(
        self,
    ) -> tuple[
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
        np.ndarray,
    ]:
        """Return the 7 aligned native output histories in documented order."""
        return self._state.compute()

    def reset(self) -> "AutomaticFibonacci":
        """Restore fresh native state without reallocating and return self."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the processed-bar count delegated to native state."""
        return len(self._state)
