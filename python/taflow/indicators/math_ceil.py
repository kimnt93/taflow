"""Persistent pointwise ceil transform."""

from typing import Any

from .._math_state import MathUnaryState
from .._native import MathCeil as _NativeMathCeil


class MathCeil(MathUnaryState):
    """Apply pointwise ceil in persistent Rust state.

    Constructing the class creates a fresh empty state. Supply chronological
    values through ``extend`` or ``append``.

    The output is a same-length ``float64`` array with no rolling warm-up.
    Domain behavior follows IEEE 754. The independent correctness oracle is
    ``talib.CEIL``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    _native_cls = _NativeMathCeil

    def append(self, _input: float) -> "MathCeil":
        """Append one value and return this indicator."""
        super().append(_input)
        return self

    def extend(self, _input: Any) -> "MathCeil":
        """Append chronological values and return this indicator."""
        super().extend(_input)
        return self

    def reset(self) -> "MathCeil":
        """Restore fresh native state and return this indicator."""
        super().reset()
        return self
