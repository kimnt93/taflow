"""Canonical native-backed order-block adapter."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import OrderBlockOperator as _Native
from .._series import as_float64_series
from .._transition import choose


class OrderBlock:
    """Causal order blocks over high, low, close and volume.

    A swing of ``internal_length`` bars that goes beyond the last swing of
    ``swing_length`` bars of its kind breaks the structure. The block is where that move
    started: at the last inner swing of the other kind.

    ``extend`` takes ``high``, ``low``, ``close`` and ``volume``, aligned histories in
    this order. ``compute`` returns five arrays, NaN on a bar without the event:

    - ``ob``: 1 for a block below a move up, -1 for one above a move down, on the bar
      that confirms the swing beyond the structure;
    - ``top`` and ``bottom``: its prices;
    - ``ob_volume``: its volume;
    - ``mitigated``: 1 or -1 when a bar reaches the far side of an open block of that
      kind: the bottom of one below a move up, the top of one above a move down.

    Parameters
    ----------
    swing_length : int, default 50
        Bars on each side of a swing of the structure.
    internal_length : int, default 5
        Bars on each side of an inner swing.
    atr_period : int, default 200
        Period of the average true range.
    threshold : float, default 2.0
        A bar whose range is at least this many times the average true range starts no
        block.
    block : {"candle", "leg"}, optional
        ``"candle"``: a block is one candle, that of the inner swing before the move;
        prices, volume and the test with ``threshold`` are its own. ``"leg"``: a block
        reaches from that swing to the end of the move, and its volume and the test are
        those of the bar that confirms the swing, ``internal_length`` bars later. Without
        it, or with ``None``, the class uses ``"leg"`` and gives a ``FutureWarning``:
        ``"candle"`` is the default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    The block of one candle is that of LuxAlgo and of ``smartmoneyconcepts``. The event
    comes later here: LuxAlgo gives it at the close beyond the structure, this class
    when the swing beyond it is confirmed.

    A block is kept until the price has crossed it. Their number has no limit, so
    memory and the time of a bar can grow with the series until ``reset``.
    """

    def __init__(
        self,
        swing_length: int = 50,
        internal_length: int = 5,
        atr_period: int = 200,
        threshold: float = 2.0,
        *,
        block: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty detector; see the class for the parameters."""
        chosen = choose(
            "block",
            block,
            "OrderBlock gives the whole move that breaks the structure as the block; "
            "from taflow 1.0 a block is the candle before that move.",
            new="candle",
            kept="leg",
        )
        self._state = _Native(
            int(swing_length),
            int(internal_length),
            int(atr_period),
            float(threshold),
            is_candle=chosen == "candle",
            keep_history=keep_history,
        )

    def append(
        self, high: float, low: float, close: float, volume: float
    ) -> "OrderBlock":
        """Append one high, low, close and volume, and return this adapter."""
        self._state.append(float(high), float(low), float(close), float(volume))
        return self

    def extend(self, high: Any, low: Any, close: Any, volume: Any) -> "OrderBlock":
        """Append four aligned histories and return this adapter."""
        arrays = [as_float64_series(value) for value in (high, low, close, volume)]
        if not all(array.shape == arrays[0].shape for array in arrays):
            raise ValueError("OHLCV series must have equal lengths")
        self._state.extend(*arrays)
        return self

    def compute(
        self,
    ) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
        """Return the aligned arrays ob, top, bottom, ob_volume and mitigated."""
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float, float, float] | None:
        """Return the five numbers of the latest bar, or ``None`` before the first."""
        return self._state.value

    def reset(self) -> "OrderBlock":
        """Restore the fresh state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed bars."""
        return adapter_length(self)
