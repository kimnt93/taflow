"""Native-backed causal rolling-Calmar adapter."""

from typing import Any

import numpy as np

from .._native import RollingCalmar as _Native
from .._adapter_protocol import adapter_length
from .._series import as_float64_series
from .._transition import choose


class RollingCalmar:
    """Compute a rolling Calmar ratio of an equity.

    ``_input`` is the required chronological equity and may be empty for a
    fresh stream. Rust owns the window, the largest drawdown as a fraction of its
    peak, NaN warm-up, and zero-denominator handling. ``compute``
    returns one aligned float array, ``value`` is the latest scalar or ``None``
    when there is no result, and lifecycle mutators return ``self``. With
    ``basis="fraction"`` it equals Wickra ``CalmarRatio`` 0.9.9 with a period of
    ``timeperiod - 1`` on the simple returns of the equity. The verifier checks the
    other basis by a direct calculation.

    Parameters
    ----------
    timeperiod : int, default 14
        Number of equity values in the window.
    basis : {"fraction", "absolute"}, optional
        ``"fraction"``: the mean simple return of a bar in the window over the
        largest drawdown, so that the scale of the equity does not matter.
        ``"absolute"``: the mean equity of the window over that drawdown, so that
        twice the equity gives twice the ratio. Without it, or with ``None``, the
        class uses ``"absolute"`` and gives a ``FutureWarning``: ``"fraction"`` is the
        default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    With ``basis="fraction"`` a window without a drawdown gives 0. A window
    has no result when an equity is not finite, or when a return starts from an
    equity that is not above 0.
    """

    def __init__(
        self,
        timeperiod: int = 14,
        *,
        basis: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty window; see the class for the parameters."""
        chosen = choose(
            "basis",
            basis,
            "RollingCalmar divides the mean equity by the drawdown, so its result "
            "grows with the scale of the equity; from taflow 1.0 it divides the mean "
            "return of a bar.",
            new="fraction",
            kept="absolute",
        )
        self._state = _Native(
            int(timeperiod),
            fraction=chosen == "fraction",
            keep_history=keep_history,
        )

    def append(self, _input: float) -> "RollingCalmar":
        """Append one observation and return this adapter."""
        self._state.append(float(_input))
        return self

    def extend(self, _input: Any) -> "RollingCalmar":
        """Append a chronological observation series and return this adapter."""
        values = as_float64_series(_input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned rolling-Calmar history."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest ratio, or ``None`` when there is none."""
        return self._state.value

    def reset(self) -> "RollingCalmar":
        """Restore fresh native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed observations."""
        return adapter_length(self)


__all__ = ["RollingCalmar"]
