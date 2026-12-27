"""Native-backed centre of the projection bands of one series."""

from typing import Any

import numpy as np

from .._native import ProjectionBands as _Native
from .._series import as_float64_series
from .._transition import choose


class ProjectionBands:
    """Middle of the projection bands of one series, or its mean.

    Mel Widner's projection bands move each high and each low of a window along its
    least-squares line to the last bar. The upper band is the largest of the highs, the
    lower one the smallest of the lows. **This class does not give these bands: they
    need the highs and the lows, and it takes one series.** With ``center="bands"`` it
    gives the middle between the two bands that this one series has.

    Parameters
    ----------
    period : int, default 20
        Bars of the window.
    center : {"bands", "mean"}, optional
        ``"bands"``: every value of the window is moved along the least-squares line of
        the window to the last bar, and the result is the middle between the largest and
        the smallest. ``"mean"``: the mean of the window, which is
        ``SimpleMovingAverage`` and projects nothing. Without it, or with ``None``, the
        class gives the mean and a ``FutureWarning``: ``"bands"`` is the default from
        taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Notes
    -----
    ``extend`` takes one chronological series. The first ``period - 1`` results are
    ``NaN``, and ``value`` is ``None`` there. With ``"bands"`` the same holds while the
    window has a NaN or an infinity; ``"mean"`` gives what the sum of such values is.
    ``append``, ``extend`` and ``reset`` return the adapter.
    """

    def __init__(
        self,
        period: int = 20,
        *,
        center: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty state; see the class for the parameters."""
        chosen = choose(
            "center",
            center,
            "ProjectionBands gives the mean of the window and projects nothing; from "
            "taflow 1.0 it gives the middle of the projection bands of the series.",
            new="bands",
            kept="mean",
        )
        self._state = _Native(
            period,
            of_bands=chosen == "bands",
            keep_history=keep_history,
        )

    def append(self, value: float) -> "ProjectionBands":
        """Append one value and return this adapter."""
        self._state.append(float(value))
        return self

    def extend(self, values: Any) -> "ProjectionBands":
        """Append a chronological series and return this adapter."""
        self._state.extend(as_float64_series(values))
        return self

    def compute(self) -> np.ndarray:
        """Return the aligned history, NaN during warm-up."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest result, or ``None`` when there is none."""
        return self._state.value

    def reset(self) -> "ProjectionBands":
        """Restore the fresh state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of processed bars."""
        return len(self._state)


__all__ = ["ProjectionBands"]
