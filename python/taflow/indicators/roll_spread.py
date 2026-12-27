"""Roll spread estimate: ``2 * sqrt(max(0, -cov(delta_p_t, delta_p_{t-1})))``."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import RollSpreadOperator as _Native
from .._series import as_float64_series


class RollSpread:
    """Roll's spread of a price: ``2 * sqrt(max(0, -cov))``.

    ``cov`` is the covariance of each price change with the change before it, over the
    last ``timeperiod`` pairs of changes. It is that of a sample: the divisor is
    ``timeperiod - 1``. A covariance of 0 or above gives 0.

    Input: ``price``, a chronological series. The changes are differences of
    prices, so the spread is in units of the price. Roll also takes returns, and then
    it is a percentage. Output: NaN on the first ``timeperiod + 1`` bars, since that
    many pairs need two prices more.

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

    def append(self, price: float) -> "RollSpread":
        """Append one observation or aligned bar to the native Rust state.

        Parameters
        ----------
        price : object
            Price series or the current price observation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.append(float(price))
        return self

    def extend(self, price: Any) -> "RollSpread":
        """Append aligned input series to the native Rust state.

        Parameters
        ----------
        price : object
            Price series or the current price observation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        price_array = as_float64_series(price)
        self._state.extend(price_array)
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

    def reset(self) -> "RollSpread":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed prices."""
        return adapter_length(self)
