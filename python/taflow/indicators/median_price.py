"""Persistent median-price transform."""

from typing import Any

from .._native import MedianPrice as _NativeMedianPrice
from .._price_state import HlPriceState


class MedianPrice(HlPriceState):
    """Compute ``(high + low) / 2`` in persistent Rust state.

    Construction creates a fresh empty state. Supply aligned chronological high and
    low series through ``extend`` or ``append``. Output has no
    rolling warm-up and maps to TA-Lib ``MEDPRICE``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    _native_cls = _NativeMedianPrice

    def append(self, high: float, low: float) -> "MedianPrice":
        """Append one aligned price tuple and return this indicator."""
        super().append(high, low)
        return self

    def extend(self, high: Any, low: Any) -> "MedianPrice":
        """Append aligned price histories and return this indicator."""
        super().extend(high, low)
        return self

    def reset(self) -> "MedianPrice":
        """Restore fresh native state and return this indicator."""
        super().reset()
        return self
