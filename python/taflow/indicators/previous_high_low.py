"""Causal prior-higher-timeframe high/low tracking with break flags."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import PreviousHighLowOperator as _Native
from .._series import as_float64_series


class PreviousHighLow:
    """High and low of the session before, and the bars beyond them.

    Inputs, in this order: ``new_session``, a flag that is true on the first bar of a
    session, ``high`` and ``low``, of equal length. ``compute`` returns four arrays, NaN
    in the first session:

    1. the highest high of the session before;
    2. its lowest low;
    3. 1 on a bar whose high is above that high, NaN on any other;
    4. 1 on a bar whose low is below that low, NaN on any other.

    The flags belong to one bar. ``previous_high_low`` of smartmoneyconcepts keeps its
    flag at 1 for the rest of the session.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.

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

    def append(self, new_session: bool, high: float, low: float) -> "PreviousHighLow":
        """Append one observation or aligned bar to the native Rust state.

        Parameters
        ----------
        new_session : object
            Boolean series marking the start of each session.
        high : object
            High-price series or the current bar high.
        low : object
            Low-price series or the current bar low.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        self._state.append(bool(new_session), float(high), float(low))
        return self

    def extend(self, new_session: Any, high: Any, low: Any) -> "PreviousHighLow":
        """Append aligned input series to the native Rust state.

        Parameters
        ----------
        new_session : object
            Boolean series marking the start of each session.
        high : object
            High-price series or the current bar high.
        low : object
            Low-price series or the current bar low.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        session_values = np.asarray(new_session, dtype=bool)
        high_values = as_float64_series(high)
        low_values = as_float64_series(low)
        if len({len(session_values), len(high_values), len(low_values)}) != 1:
            raise ValueError("new_session, high, and low must have equal lengths")
        self._state.extend(session_values, high_values, low_values)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
        """Return the aligned output history as a NumPy array.

        Returns
        -------
        numpy.ndarray or tuple of numpy.ndarray
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._state.compute()

    @property
    def value(self) -> object:
        """Return the latest computed value, or None during warm-up.

        Returns
        -------
        float, tuple, or None
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._state.value

    def reset(self) -> "PreviousHighLow":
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
