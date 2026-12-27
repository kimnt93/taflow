"""Canonical native-backed BOS/CHOCH adapter."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import BreakOfStructureChangeOfCharacterOperator as _Native
from .._series import as_float64_series
from .._transition import choose


class BreakOfStructureChangeOfCharacter:
    """Causal BOS and CHOCH events over required high, low, and close series.
    swing_length controls swing confirmation; outputs are bos, choch, level,
    broken with NaN until an event exists.

    Parameters
    ----------
    swing_length : int, default 5
        Bars on each side of a swing, none of them above its high, or below its low.
        A bar that is both a high and a low is no swing.
    structure_from : {"swings", "bars"}, optional
        Where the four points of a structure come from: low, high, higher low and
        higher high, or the opposite. ``"swings"``: from the last four swings that
        alternate, with any number of bars between them; in a run of highs, or of
        lows, the strongest is the point. ``"bars"``: from the last four bars, each of
        which must be a swing; there is never an event with a ``swing_length`` above 1.
        Without it, or with ``None``, the class uses ``"bars"`` and gives a
        ``FutureWarning``: ``"swings"`` is the default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    With ``"swings"`` a structure has one event, at the bar that first completes it: a
    stronger fourth point later on gives no second one. Each break of structure that
    ``smartmoneyconcepts`` ``bos_choch`` 0.0.27 finds in the same swings, with the
    weaker ones of each run left out, is an event here at that bar or an earlier one.
    There are more events here, because that library looks ahead: it deletes a
    structure whose level no later close breaks, or a newer one breaks first or on the
    same bar. It also leaves out a structure whose third point is beyond its second.
    Its change of character is another pattern of the four points.
    """

    def __init__(
        self, swing_length: int = 5, *, structure_from: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty detector; see the class for the parameters."""
        chosen = choose(
            "structure_from",
            structure_from,
            "BreakOfStructureChangeOfCharacter counts a bar without a swing as a "
            "point of the structure, so it has no event with a swing_length above 1; "
            "from taflow 1.0 only swings count.",
            new="swings",
            kept="bars",
        )
        self._state = _Native(
            int(swing_length),
            from_swings=chosen == "swings",
            keep_history=keep_history,
        )

    def append(
        self, high: float, low: float, close: float
    ) -> "BreakOfStructureChangeOfCharacter":
        self._state.append(float(high), float(low), float(close))
        return self

    def extend(
        self, high: Any, low: Any, close: Any
    ) -> "BreakOfStructureChangeOfCharacter":
        high_values = as_float64_series(high)
        low_values = as_float64_series(low)
        close_values = as_float64_series(close)
        if not (high_values.shape == low_values.shape == close_values.shape):
            raise ValueError("high, low, and close must have equal lengths")
        self._state.extend(high_values, low_values, close_values)
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
        return self._state.compute()

    @property
    def value(self) -> tuple[float, float, float, float] | None:
        return self._state.value

    def reset(self) -> "BreakOfStructureChangeOfCharacter":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return adapter_length(self)
