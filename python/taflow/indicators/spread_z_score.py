"""Pairs-trading z-score of the rolling OLS spread ``y - beta*x``."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import SpreadZScoreOperator as _Native
from .._series import as_float64_series


class SpreadZScore:
    """Z-score of the spread ``y - ratio * x`` of two prices over a window.

    ``ratio`` is the slope of the least-squares line of ``y`` on ``x`` in the window, as
    in ``HedgeRatio``. The result is the last spread less the mean of the window's
    spreads, over their standard deviation with the divisor ``timeperiod``. A window in
    which ``y`` stands still gives 0; when only ``x`` does, the spread is ``y``.

    When a line runs through all points of a window no spread is left, and the result
    is a rounding error over another: a number near 1 or -1, or 0.

    Inputs, in this order: ``x`` and ``y``, of equal length. Output: NaN on the first
    ``timeperiod - 1`` bars.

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

    def append(self, x: float, y: float) -> "SpreadZScore":
        """Append one observation or aligned bar to the native Rust state.

        Parameters
        ----------
        x : object
            First aligned input series or scalar observation.
        y : object
            Second aligned input series or scalar observation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.append(float(x), float(y))
        return self

    def extend(self, x: Any, y: Any) -> "SpreadZScore":
        """Append aligned input series to the native Rust state.

        Parameters
        ----------
        x : object
            First aligned input series or scalar observation.
        y : object
            Second aligned input series or scalar observation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        x_array = as_float64_series(x)
        y_array = as_float64_series(y)
        if x_array.shape != y_array.shape:
            raise ValueError("x and y must have equal lengths")
        self._state.extend(x_array, y_array)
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

    def reset(self) -> "SpreadZScore":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed pairs."""
        return adapter_length(self)
