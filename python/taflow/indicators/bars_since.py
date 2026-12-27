"""Native-backed bars-since signal adapter."""

from typing import Any

import numpy as np

from .._native import BarsSinceOperator as _Native
from .._series import as_bool_series
from .._transition import choose


class BarsSince:
    """Count bars since the most recent true condition.

    ``condition`` is the required chronological boolean series and may be
    empty for a fresh stream. ``compute`` returns one aligned float array and
    ``value`` is the latest scalar or ``None`` when no output exists. Lifecycle
    mutators return ``self``. No independent external oracle is available for
    this stateful signal definition.

    Parameters
    ----------
    before_first : {"nan", "zero"}, optional
        What the bars before the first true condition give. ``"nan"``: no value,
        which is ``NaN`` in the history and ``None`` as ``value``. ``"zero"``: a
        count from 0, as if the first bar were true. Without it, or with ``None``,
        the class counts from 0 and gives a ``FutureWarning``: ``"nan"`` is the
        default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    A ``NaN`` condition is not true with ``before_first="nan"``: it is one more bar
    since the last true one. With ``"zero"`` it counts as true, as it does in
    ``bool(float("nan"))``.
    """

    def __init__(
        self,
        *,
        before_first: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty counter; see the class for ``before_first``."""
        chosen = choose(
            "before_first",
            before_first,
            "BarsSince counts from 0 before the first true condition; from taflow "
            "1.0 it returns NaN there.",
            new="nan",
            kept="zero",
        )
        self._nan_is_true = chosen == "zero"
        self._state = _Native(
            nan_before_first=chosen == "nan",
            keep_history=keep_history,
        )

    def append(self, condition: bool) -> "BarsSince":
        """Append one condition and return this adapter."""
        self._state.append(condition)
        return self

    def extend(self, condition: Any) -> "BarsSince":
        """Append a chronological boolean condition series."""
        values = as_bool_series(condition, nan_is_true=self._nan_is_true)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned bars-since counts."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest count, or ``None`` when there is none."""
        return self._state.value

    def reset(self) -> "BarsSince":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed conditions."""
        return len(self._state)


__all__ = ["BarsSince"]
