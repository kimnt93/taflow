"""Native-backed rolling variance ratio."""

from typing import Any
import numpy as np
from .._native import RollingVarianceRatio as _Native
from .._series import as_float64_series
from .._transition import choose


class RollingVarianceRatio:
    """Rolling variance ratio for paired series, with period and aggregation ``q``.

    Parameters
    ----------
    period : int, default 60
        Number of pairs in the window.
    q : int, default 2
        Bars of the longer horizon.
    ratio_of : {"horizons", "series"}, optional
        ``"horizons"``: the variance of the changes of the spread ``a - b`` over
        ``q`` bars, over ``q`` times that of its changes over one bar. In a long
        window it is near 1 for a random walk, below 1 for a spread that returns to
        its mean and above 1 for one that trends. It equals Wickra ``VarianceRatio``
        0.9.9. ``"series"``: the variance of ``a`` over that of ``b``; ``q`` has no
        effect. Without it, or with ``None``, the class uses ``"series"`` and gives a
        ``FutureWarning``: ``"horizons"`` is the default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    The ratio is not corrected for the length of the window: for a random walk its
    mean is about ``(period - 1 - q) / (period - 2)``. That is 0.98 for 60 and 2, but
    0.5 for 60 and 30, so take a ``period`` much longer than ``q``.

    With ``"horizons"`` ``q`` must be at least 2 and ``period`` at least ``q + 2``. A
    spread whose changes are all equal gives 1, and a window with a value that is not
    finite has no result.
    """

    def __init__(
        self, period: int = 60, q: int = 2, *, ratio_of: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty window; see the class for the parameters."""
        chosen = choose(
            "ratio_of",
            ratio_of,
            "RollingVarianceRatio gives the variance of a over that of b and ignores "
            "q; from taflow 1.0 it compares the changes of a - b over q bars with "
            "those over one bar.",
            new="horizons",
            kept="series",
        )
        self._state = _Native(
            period,
            q,
            horizons=chosen == "horizons",
            keep_history=keep_history,
        )

    def append(self, a: float, b: float) -> "RollingVarianceRatio":
        self._state.append(float(a), float(b))
        return self

    def extend(self, a: Any, b: Any) -> "RollingVarianceRatio":
        x, y = as_float64_series(a), as_float64_series(b)
        if len(x) != len(y):
            raise ValueError("a and b must have equal lengths")
        self._state.extend(x, y)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "RollingVarianceRatio":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return len(self._state)
