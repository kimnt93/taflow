"""Descriptive stateful interface for the Directional Movement Index."""

from .._native import DirectionalMovementIndex as _NativeDirectionalMovementIndex
from typing import Any

import numpy as np

from .._series import as_float64_series


class DirectionalMovementIndex:
    """Incrementally compute Wilder's Directional Movement Index

    Parameters
    ----------
    Construct with configuration values only; supply input series through ``extend``.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Returns
    -------
    DirectionalMovementIndex
        A persistent native-backed indicator adapter.
    """

    def __init__(
        self,
        period: int = 14,
        *,
        keep_history: int | None = None,
    ) -> None:
        """Create an empty configured DX state."""
        self._state = _NativeDirectionalMovementIndex(period, keep_history=keep_history)

    def append(self, high: object, low: object, close: object) -> "DirectionalMovementIndex":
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

    def extend(self, high: object, low: object, close: object) -> "DirectionalMovementIndex":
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
        arrays = tuple(as_float64_series(series) for series in (high, low, close))
        if any(array.shape != arrays[0].shape for array in arrays[1:]):
            raise ValueError("high, low, and close must have equal lengths")
        self._state.extend(*arrays)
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

    def reset(self) -> "DirectionalMovementIndex":
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
