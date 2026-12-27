"""Rolling standard deviation of log returns (close-to-close volatility)."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import CloseToCloseSigmaOperator as _Native
from .._series import as_float64_series


class CloseToCloseSigma:
    """Volatility of a price from its closes, in percent for a year.

    It is ``100 * sqrt(252) * s``, where ``s`` is the standard deviation of the last
    ``timeperiod`` log returns. A year has 252 bars, so the scale holds for daily bars.
    The divisor is ``timeperiod``; ``volatility`` of the R package TTR divides by
    ``timeperiod - 1`` and gives a fraction.

    Input: ``close``, a chronological series. Output: NaN on the first ``timeperiod``
    bars.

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

    def append(self, close: float) -> "CloseToCloseSigma":
        """Append one observation or aligned bar to the native Rust state.

        Parameters
        ----------
        close : object
            Close-price series or the current bar close.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.append(float(close))
        return self

    def extend(self, close: Any) -> "CloseToCloseSigma":
        """Append aligned input series to the native Rust state.

        Parameters
        ----------
        close : object
            Close-price series or the current bar close.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        close_array = as_float64_series(close)
        self._state.extend(close_array)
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

    def reset(self) -> "CloseToCloseSigma":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed closes."""
        return adapter_length(self)
