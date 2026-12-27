"""Persistent Commodity Channel Index indicator."""

from __future__ import annotations

from typing import Any

import numpy as np

from .._native import CommodityChannelIndex as _NativeCommodityChannelIndex
from .._series import as_float64_series


class CommodityChannelIndex:
    """Compute CCI history once, then continue it with new HLC bars

    Parameters
    ----------
    Construct with configuration values only; supply input series through ``extend``.

    Returns
    -------
    CommodityChannelIndex
        A persistent native-backed indicator adapter.
    """

    def __init__(
        self,
        timeperiod: int = 14,
        *,
        high_column: str = 'high',
        low_column: str = 'low',
        close_column: str = 'close',
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty configured native state.

        Parameters
        ----------
        timeperiod : object
            Trailing window length in bars.
        high_column : object
            Input parameter or configuration value for this operation.
        low_column : object
            Input parameter or configuration value for this operation.
        close_column : object
            Input parameter or configuration value for this operation.
        keep_history : int, optional
            Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self._state = _NativeCommodityChannelIndex(
            timeperiod,
            keep_history=keep_history,
        )

    def append(self, high: float, low: float, close: float) -> "CommodityChannelIndex":
        """Append one observation or aligned bar to the native Rust state.

        Parameters
        ----------
        high : object
            High-price series or the current bar high.
        low : object
            Low-price series or the current bar low.
        close : object
            Close-price series or the current bar close.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.append(float(high), float(low), float(close))
        return self

    def extend(
        self,
        high: Any,
        low: Any,
        close: Any,
        *,
        high_column: str = "high",
        low_column: str = "low",
        close_column: str = "close",
    ) -> "CommodityChannelIndex":
        """Append aligned input series to the native Rust state.

        Parameters
        ----------
        high : object
            High-price series or the current bar high.
        low : object
            Low-price series or the current bar low.
        close : object
            Close-price series or the current bar close.
        high_column : object
            Input parameter or configuration value for this operation.
        low_column : object
            Input parameter or configuration value for this operation.
        close_column : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        if low is None and close is None and hasattr(high, "columns"):
            frame = high
            high = as_float64_series(frame, column=high_column)
            low = as_float64_series(frame, column=low_column)
            close = as_float64_series(frame, column=close_column)
        elif low is None or close is None:
            raise ValueError("high, low, and close must be provided together")
        else:
            high = as_float64_series(high)
            low = as_float64_series(low)
            close = as_float64_series(close)

        self._state.extend(high, low, close)
        return self

    def compute(self) -> np.ndarray:
        """Return the complete aligned history produced by Rust.

        Returns
        -------
        numpy.ndarray or tuple of numpy.ndarray
            One output per processed bar, including NaN warm-up positions."""

        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest computed value, or None during warm-up.

        Returns
        -------
        float, tuple, or None
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._state.value

    @property
    def timeperiod(self) -> int:
        """Execute the timeperiod operation through the native Rust implementation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._state.timeperiod

    def reset(self) -> "CommodityChannelIndex":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Execute the __len__ operation through the native Rust implementation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return len(self._state)


__all__ = ["CommodityChannelIndex"]
