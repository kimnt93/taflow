"""Persistent highest-since-condition interface."""

from typing import Any

from .._condition_value_adapter import ConditionValueAdapter
from .._native import HighestSinceOperator
from .._transition import choose


class HighestSince(ConditionValueAdapter):
    """The highest input since the last true condition, that bar included.

    ``extend`` takes ``condition`` and ``_input``, two aligned histories in this order.
    A true condition starts again with the input of its own bar. It is ``HighestSince``
    of AmiBroker.

    Parameters
    ----------
    before_first : {"nan", "start"}, optional
        What the bars before the first true condition give. ``"nan"``: no value, which
        is ``NaN`` in the history and ``None`` as ``value``. ``"start"``: the highest
        input since the first bar, as if its condition were true. Without it, or with
        ``None``, the class starts at the first bar and gives a ``FutureWarning``:
        ``"nan"`` is the default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    A ``NaN`` condition is true, as it is in ``bool(float("nan"))``. A ``NaN`` input
    after a number is passed over.
    """

    _native_cls = HighestSinceOperator

    def __init__(
        self,
        *,
        before_first: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty state; see the class for ``before_first``."""
        chosen = choose(
            "before_first",
            before_first,
            "HighestSince gives the highest input since the first bar before the first "
            "true condition; from taflow 1.0 it returns NaN there.",
            new="nan",
            kept="start",
        )
        self._state = self._native_cls(
            nan_before_first=chosen == "nan",
            keep_history=keep_history,
        )

    def append(self, condition: bool, _input: float) -> "HighestSince":
        super().append(condition, _input)
        return self

    def extend(self, condition: Any, _input: Any) -> "HighestSince":
        super().extend(condition, _input)
        return self

    def reset(self) -> "HighestSince":
        super().reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed condition/input pairs."""
        return super().__len__()
