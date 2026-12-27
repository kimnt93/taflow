"""Garman-Klass with the overnight term added (GK-Yang-Zhang)."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import GarmanKlassYangZhangOperator as _Native
from .._series import as_float64_series


class GarmanKlassYangZhang:
    """Volatility from candles after Garman, Klass, Yang and Zhang, in percent for a year.

    It is ``100 * sqrt(252 * mean)``. The mean is that of the last ``timeperiod`` bars of
    ``ln(open / close before)^2 + ln(high / low)^2 / 2 - (2 ln 2 - 1) ln(close / open)^2``.
    A year has 252 bars, so the scale holds for daily bars. ``volatility`` with
    ``calc="gk.yz"`` of the R package TTR gives the same as a fraction.

    Inputs, in this order: ``_open``, ``high``, ``low``, ``close``, of equal length.
    Output: NaN on the first ``timeperiod`` bars, and 0 where the price stands still.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.
    """

    def __init__(
        self,
        timeperiod: int = 20,
        *,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty configured native state.

        Parameters
        ----------
        timeperiod : int, default 20
            Bars of the window.
        keep_history : int, optional
            Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self._state = _Native(timeperiod, keep_history=keep_history)

    def append(
        self, _open: float, high: float, low: float, close: float
    ) -> "GarmanKlassYangZhang":
        """Append one observation or aligned bar to the native Rust state.

        Parameters
        ----------
        _open : object
            Open-price series or the current bar open.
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
        self._state.append(float(_open), float(high), float(low), float(close))
        return self

    def extend(
        self, _open: Any, high: Any, low: Any, close: Any
    ) -> "GarmanKlassYangZhang":
        """Append aligned input series to the native Rust state.

        Parameters
        ----------
        _open : object
            Open-price series or the current bar open.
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
        arrays = tuple(as_float64_series(value) for value in (_open, high, low, close))
        if not all(array.shape == arrays[0].shape for array in arrays[1:]):
            raise ValueError("_open, high, low, and close must have equal lengths")
        self._state.extend(*arrays)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned output history as a NumPy array.

        Returns
        -------
        numpy.ndarray or tuple of numpy.ndarray
            The updated adapter, native value, aligned output array, or execution node.
        """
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

    def reset(self) -> "GarmanKlassYangZhang":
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
