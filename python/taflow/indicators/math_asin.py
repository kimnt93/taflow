"""Persistent pointwise asin transform."""

from typing import Any

from .._math_state import MathUnaryState
from .._native import MathAsin as _NativeMathAsin


class MathAsin(MathUnaryState):
    """Apply pointwise asin in persistent Rust state.

    Constructing the class creates a fresh empty state. Supply chronological
    values through ``extend`` or ``append``.

    The output is a same-length ``float64`` array with no rolling warm-up.
    Domain behavior follows IEEE 754. The independent correctness oracle is
    ``talib.ASIN``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    _native_cls = _NativeMathAsin

    def append(self, _input: float) -> "MathAsin":
        """Append one value and return this indicator."""
        super().append(_input)
        return self

    def extend(self, _input: Any) -> "MathAsin":
        """Append chronological values and return this indicator."""
        super().extend(_input)
        return self

    def reset(self) -> "MathAsin":
        """Restore fresh native state and return this indicator."""
        super().reset()
        return self
