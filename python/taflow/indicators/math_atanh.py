"""Persistent pointwise atanh transform."""

from typing import Any

from .._math_state import MathUnaryState
from .._native import MathAtanh as _NativeMathAtanh


class MathAtanh(MathUnaryState):
    """Apply pointwise atanh in persistent Rust state.

    Constructing the class creates a fresh empty state. Supply chronological
    values through ``extend`` or ``append``.

    The output is a same-length ``float64`` array with no rolling warm-up.
    Domain behavior follows IEEE 754. The independent correctness oracle is
    ``np.arctanh``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    _native_cls = _NativeMathAtanh

    def append(self, _input: float) -> "MathAtanh":
        """Append one value and return this indicator."""
        super().append(_input)
        return self

    def extend(self, _input: Any) -> "MathAtanh":
        """Append chronological values and return this indicator."""
        super().extend(_input)
        return self

    def reset(self) -> "MathAtanh":
        """Restore fresh native state and return this indicator."""
        super().reset()
        return self
