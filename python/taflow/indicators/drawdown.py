"""Persistent percentage drawdown from the running maximum."""

from typing import Any

import numpy as np

from .._native import Drawdown as _Native
from .._adapter_protocol import adapter_length
from .._series import as_float64_series


class Drawdown:
    """Drawdown from the running maximum, as a fraction: -0.1 is 10 % below it.

    ``_input`` is the required chronological series and may be empty for a
    fresh stream. Each output is ``input / running_maximum - 1`` (or zero when
    the running maximum is zero), so ``compute`` returns one aligned float
    array and ``value`` is the latest scalar or ``None`` before the first bar.
    Lifecycle mutators return ``self``. The independent oracle is pandas
    ``Series.cummax``.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, *, keep_history: int | None = None) -> None:
        """Initialize an empty configured native state.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self._state = _Native(keep_history=keep_history)

    def append(self, _input: float) -> "Drawdown":
        """Append one observation or aligned bar to the native Rust state.

        Parameters
        ----------
        _input : object
            Input series or the current scalar observation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "Drawdown":
        """Append aligned input series to the native Rust state.

        Parameters
        ----------
        _input : object
            Input series or the current scalar observation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        values = as_float64_series(_input)
        self._state.extend(values)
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

    def __len__(self) -> int:
        """Return the number of observations consumed by this state."""
        return adapter_length(self)

    def reset(self) -> "Drawdown":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self


__all__ = ["Drawdown"]
