"""Persistent pointwise radians transform."""

from typing import Any

from .._math_state import MathUnaryState
from .._native import MathRadians as _NativeMathRadians


class MathRadians(MathUnaryState):
    """Apply pointwise radians in persistent Rust state.

    Constructing the class creates a fresh empty state. Supply chronological
    values through ``extend`` or ``append``.

    The output is a same-length ``float64`` array with no rolling warm-up.
    Domain behavior follows IEEE 754. The independent correctness oracle is
    ``np.radians``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    _native_cls = _NativeMathRadians

    def append(self, _input: float) -> "MathRadians":
        """Append one value and return this indicator."""
        super().append(_input)
        return self

    def extend(self, _input: Any) -> "MathRadians":
        """Append chronological values and return this indicator."""
        super().extend(_input)
        return self

    def reset(self) -> "MathRadians":
        """Restore fresh native state and return this indicator."""
        super().reset()
        return self
