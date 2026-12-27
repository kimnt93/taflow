"""Native-backed causal rolling fractal-dimension adapter."""

from typing import Any

import numpy as np

from .._native import FractalDimensionOperator as _Native
from .._series import as_float64_series
from .._transition import choose


class FractalDimension:
    """Rolling fractal dimension of a price path: ``2 - H``, from the rescaled range.

    ``H`` is the slope of ``log(R/S)`` on ``log(n)`` for two lengths ``n``: the whole
    window, and the mean of its two halves. ``R`` is the range of the sums of the
    deviations from the mean, and ``S`` the standard deviation with the divisor ``n``.
    ``H`` is held between 0 and 1. A path without memory has a dimension near 1.5, a
    trend one below it, and a path that turns back often one above it.

    Parameters
    ----------
    timeperiod : int, default 20
        Values of the rescaled range, at least 4.
    rescaled_range_of : {"returns", "prices"}, optional
        ``"returns"``: the log returns of the prices, as the method asks for.
        ``"prices"``: the prices themselves; a random walk then has a dimension near
        1.1, and exactly 1 on nearly half of the bars. Without it, or with ``None``, the
        class takes the prices and gives a ``FutureWarning``: ``"returns"`` is the
        default from taflow 1.0.
    keep_history : int, optional
        Newest outputs to keep for ``compute``, at least 1. Without it all are kept.

    Raises
    ------
    ValueError
        If ``timeperiod`` is less than 4.

    Notes
    -----
    ``extend`` takes chronological prices. The first result comes with the price number
    ``timeperiod`` for ``"prices"``, and one bar later for ``"returns"``.

    With ``"returns"`` a window that holds a price that is 0, below 0, NaN or infinite
    has no result: ``NaN`` in the history, ``None`` as ``value``. A window without any
    range, such as one of equal prices, gives 1.5.

    A short window gives an ``H`` that is too high: over random walks the mean of this
    dimension is about 1.42 for a ``timeperiod`` of 20.
    """

    def __init__(
        self,
        timeperiod: int = 20,
        *,
        rescaled_range_of: str | None = None,
        keep_history: int | None = None,
    ) -> None:
        """Initialize an empty state; see the class for the parameters."""
        chosen = choose(
            "rescaled_range_of",
            rescaled_range_of,
            "FractalDimension takes the rescaled range of the prices, so it is far too "
            "low; from taflow 1.0 it takes that of their log returns.",
            new="returns",
            kept="prices",
        )
        self._state = _Native(
            timeperiod,
            of_returns=chosen == "returns",
            keep_history=keep_history,
        )

    def append(self, price: float) -> "FractalDimension":
        """Append one price and return this adapter for method chaining."""
        self._state.append(float(price))
        return self

    def extend(self, prices: Any) -> "FractalDimension":
        """Append a chronological price series and return this adapter."""
        self._state.extend(as_float64_series(prices))
        return self

    def compute(self) -> np.ndarray:
        """Return aligned fractal-dimension history as a NumPy array."""
        return self._state.compute()

    @property
    def value(self) -> float | None:
        """Return the latest dimension, or ``None`` during warm-up."""
        return self._state.value

    def reset(self) -> "FractalDimension":
        """Reset native state and return this adapter for method chaining."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the processed-price count delegated to native state."""
        return len(self._state)


__all__ = ["FractalDimension"]
