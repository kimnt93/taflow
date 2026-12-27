"""Causal equal-high/equal-low detection."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import EqualHighsLowsOperator as _Native
from .._series import as_float64_series


class EqualHighsLows:
    """Two swings of one kind in a row at nearly the same price.

    A swing is a bar without a higher high, or a lower low, within ``eq_len`` bars; it
    is confirmed ``eq_len`` bars later. It is equal to the swing of its kind before it
    when their prices differ by less than ``eq_threshold`` times the average true range
    of Wilder at the bar of the confirmation. That is the rule of the script Smart Money
    Concepts of LuxAlgo.

    Inputs, in this order: ``high``, ``low``, ``close``, of equal length. ``compute``
    returns three arrays, NaN on a bar without such an event:

    1. 1 on a bar that confirms an equal high;
    2. 1 on a bar that confirms an equal low;
    3. the price of the new swing.

    There is no event before the average true range has its first value, at bar number
    ``atr_period + 1``.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.
    """

    def __init__(
        self,
        eq_len: int = 3,
        atr_period: int = 200,
        eq_threshold: float = 0.1,
        *,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty configured native state.

        Parameters
        ----------
        eq_len : int, default 3
            Bars on each side of a swing.
        atr_period : int, default 200
            Bars of the average true range.
        eq_threshold : float, default 0.1
            Largest difference of two prices, as a part of that range.
        keep_history : int, optional
            Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self._state = _Native(
            eq_len,
            atr_period,
            eq_threshold,
            keep_history=keep_history,
        )

    def append(self, high: float, low: float, close: float) -> "EqualHighsLows":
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

    def extend(self, high: Any, low: Any, close: Any) -> "EqualHighsLows":
        """Append aligned input series to the native Rust state.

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
        high_array = as_float64_series(high)
        low_array = as_float64_series(low)
        close_array = as_float64_series(close)
        if not (high_array.shape == low_array.shape == close_array.shape):
            raise ValueError("high, low, and close must have equal lengths")
        self._state.extend(high_array, low_array, close_array)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """Return the aligned output history as a NumPy array.

        Returns
        -------
        numpy.ndarray or tuple of numpy.ndarray
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float] | None:
        """Return the latest computed value, or None during warm-up.

        Returns
        -------
        float, tuple, or None
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._state.value

    def reset(self) -> "EqualHighsLows":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed bars."""
        return adapter_length(self)
