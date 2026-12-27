"""Public adapter for the native RollingRecoveryFactor state."""

from typing import Any

import numpy as np

from .._native import RollingRecoveryFactor as _Native
from .._series import as_float64_series
from .._transition import choose


class RollingRecoveryFactor:
    """Measure rolling net equity change relative to maximum drawdown.

    Rust owns the rolling window, arithmetic, warm-up, and aligned output
    history. With ``basis="fraction"`` a window equals Wickra ``RecoveryFactor``
    0.9.9 on its values; TA-Lib has no direct equivalent.

    Parameters
    ----------
    timeperiod : int, default 14
        Number of equity values in the window.
    basis : {"fraction", "absolute"}, optional
        ``"fraction"``: the return over the window, ``last / first - 1``, over the
        largest drawdown, so that the scale of the equity does not matter.
        ``"absolute"``: the change ``last - first`` over that drawdown, so that
        twice the equity gives twice the ratio. Without it, or with ``None``, the
        class uses ``"absolute"`` and gives a ``FutureWarning``: ``"fraction"`` is the
        default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    With ``basis="fraction"`` a window without a drawdown gives 0. A window
    has no result when an equity is not finite, or when the first one is not above
    0; Wickra leaves out a value that is not finite.

    Raises
    ------
    ValueError
        If the window or another configuration value is invalid.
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
            "RollingRecoveryFactor divides the change of the equity by the drawdown, "
            "so its result grows with the scale of the equity; from taflow 1.0 it "
            "divides the return.",
            new="fraction",
            kept="absolute",
        )
        self._state = _Native(
            int(timeperiod),
            fraction=chosen == "fraction",
            keep_history=keep_history,
        )

    def append(self, value: float) -> "RollingRecoveryFactor":
        """Append one observation and return this instance."""
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "RollingRecoveryFactor":
        """Append a chronological series and return this instance."""
        self._state.extend(as_float64_series(values))
        return self

    @property
    def value(self) -> float | None:
        """Return the latest result, or ``None`` when there is none."""
        return self._state.value

    def compute(self) -> np.ndarray:
        """Return aligned results, including warm-up ``NaN`` positions."""
        return self._state.compute()

    def reset(self) -> "RollingRecoveryFactor":
        """Restore fresh-state behavior and return this instance."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of observations processed by Rust."""
        return len(self._state)


__all__ = ["RollingRecoveryFactor"]
