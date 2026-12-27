from typing import Any
import numpy as np
from .._native import RollingCoefficientOfDetermination as _Native
from .._series import as_float64_series


class RollingCoefficientOfDetermination:
    """Share of the variance of ``y`` that a line on ``x`` explains, over a window.

    It is ``1 - (squares left by the least-squares line) / (squares about the mean)``,
    which is the square of the correlation. A window in which ``x`` or ``y`` stands still
    gives 0.

    Inputs, in this order: ``x`` and ``y``, of equal length. ``period`` defaults to 20.
    Output: NaN on the first ``period - 1`` bars.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(self, period: int = 20, *, keep_history: int | None = None) -> None:
        self._state = _Native(period, keep_history=keep_history)

    def append(self, x: float, y: float) -> "RollingCoefficientOfDetermination":
        self._state.append(float(x), float(y))
        return self

    def extend(self, x: Any, y: Any) -> "RollingCoefficientOfDetermination":
        a, b = as_float64_series(x), as_float64_series(y)
        if len(a) != len(b):
            raise ValueError("x and y must have equal lengths")
        self._state.extend(a, b)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "RollingCoefficientOfDetermination":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
