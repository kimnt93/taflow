"""Rolling OLS hedge ratio over price levels."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import HedgeRatioOperator as _Native
from .._series import as_float64_series


class HedgeRatio:
    """Slope of the least-squares line of ``y`` on ``x`` over a window of prices.

    The line has a constant: ``y = a + ratio * x``. A window in which ``x`` stands still
    gives 0.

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

    def append(self, x: float, y: float) -> "HedgeRatio":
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

    def extend(self, x: Any, y: Any) -> "HedgeRatio":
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
        x_values = as_float64_series(x)
        y_values = as_float64_series(y)
        if len(x_values) != len(y_values):
            raise ValueError("x and y must have equal lengths")
        self._state.extend(x_values, y_values)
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

    def reset(self) -> "HedgeRatio":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self

    def __len__(self) -> int:
        return adapter_length(self)
