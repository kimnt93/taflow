"""Native-backed session volume-profile adapter."""

from typing import Any

import numpy as np

from .._native import SessionVolumeLevels as _NativeSessionVolumeLevels
from .._series import as_bool_series, as_float64_series
from .._transition import NOT_GIVEN, warn_of_change

_BINS = 24


class SessionVolumeLevels:
    """Compute session point-of-control and value-area levels.

    ``high``, ``low``, ``close``, ``volume``, and boolean ``anchor`` are
    supplied to ``extend`` as aligned histories in that order. ``compute``
    returns ``(point_of_control, value_area_high, value_area_low)`` arrays.
    Rust owns binning, session resets, warm-up, and output alignment; lifecycle
    mutators return ``self`` and reject unequal lengths before mutation.

    Parameters
    ----------
    bins : int, default 24
        Number of bins between the low and the high of the first bar of a session.
        A later high adds no bin, and a later low moves all bins with their
        volume. It has no meaning beside ``bin_size``: any other number than the
        default is then refused.
    value_area : float, default 0.7
        Share of the volume that the value area holds.
    bin_size : float or None, optional
        Width of a bin in units of the price. Bin ``k`` holds the prices from
        ``k * bin_size`` up to, but not including, ``(k + 1) * bin_size``, so the
        volume of a bar stays at its close. ``None`` keeps ``bins``. Without
        ``bin_size`` the class uses ``bins`` and gives a ``FutureWarning``: from
        taflow 1.0 a ``bin_size`` is needed.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    With ``bin_size`` the point of control is the centre of the bin with the most
    volume, the lowest one on a tie. From it the value area grows by one bin at a
    time, to the side with more volume, down on a tie, until it holds its share;
    its two levels are the centres of its last bins.

    - ``high`` and ``low`` are not used.
    - A close within the rounding of f64 of an edge is on the edge: 100.3 is in the
      bin from 100.3 for a ``bin_size`` of 0.1.
    - A bar books no volume when its volume is not a finite number above 0, or
      when its close is not finite or is 2**53 bins or more away from 0. The levels
      then stay, and are ``NaN`` before the first volume of a session.
    - A ``bin_size`` that is not a finite number above 0 is refused.
    - Memory grows with the bins that hold volume, at most one for each bar of the
      session. A bar looks at the bins of the value area.
    """

    def __init__(
        self,
        bins: int = _BINS,
        value_area: float = 0.7,
        *,
        bin_size: float | None = NOT_GIVEN,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty profile; see the class for the parameters."""
        if bin_size is NOT_GIVEN:
            warn_of_change(
                "SessionVolumeLevels divides the range of the first bar into bins "
                "and moves their volume with each new low; from taflow 1.0 bins stay "
                "where they are and need a bin_size. Pass bin_size=<width in price "
                "units> for the new result or bin_size=None to keep this one."
            )
            bin_size = None
        if bin_size is not None and bins != _BINS:
            raise ValueError("bins has no effect with bin_size: pass only one of them")
        self._state = _NativeSessionVolumeLevels(
            int(bins),
            float(value_area),
            None if bin_size is None else float(bin_size),
            keep_history=keep_history,
        )

    def append(
        self,
        high: float,
        low: float,
        close: float,
        volume: float,
        anchor: bool,
    ) -> "SessionVolumeLevels":
        """Append one high/low/close/volume/anchor bar in that order."""
        self._state.append(
            float(high), float(low), float(close), float(volume), bool(anchor)
        )
        return self

    def extend(
        self, high: Any, low: Any, close: Any, volume: Any, anchor: Any
    ) -> "SessionVolumeLevels":
        """Append aligned high/low/close/volume/anchor histories in that order."""
        arrays = (
            as_float64_series(high),
            as_float64_series(low),
            as_float64_series(close),
            as_float64_series(volume),
            as_bool_series(anchor),
        )
        if len({len(array) for array in arrays}) != 1:
            raise ValueError("high, low, close, volume, and anchor must have equal lengths")
        self._state.extend(*arrays)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
        """Return aligned point-of-control and value-area arrays."""
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float] | None:
        """Return the latest three-level tuple, or ``None`` before warm-up."""
        return self._state.value

    def reset(self) -> "SessionVolumeLevels":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed bars."""
        return len(self._state)


__all__ = ["SessionVolumeLevels"]
