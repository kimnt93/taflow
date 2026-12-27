"""The made-up series that the formulas and the classes are compared on.

The market and its awkward changes are those of `tests/differential`; here they
are shorter, because a formula reads its whole past again at every bar.
"""

from __future__ import annotations

import numpy as np

from tests.differential import market_series
from tests.differential.market_series import Series
from tests.differential.seeds import generator

BARS = 160
NAN_BARS = (50, 52, 60)


def _with_jumps(market: Series) -> Series:
    """Move the level of all prices at some bars, up and down by a third."""
    bars = np.arange(BARS)
    level = np.where(bars % 53 < 26, 1.0, 1.5)
    return market | {key: market[key] * level for key in market_series.PRICES}


def _with_large_values(market: Series) -> Series:
    scaled = {key: market[key] * 1e9 for key in market_series.PRICES}
    return market | scaled | {"volume": market["volume"] * 1e6}


def make_series(inputs: list[str]) -> dict[str, list[np.ndarray]]:
    """Return the inputs of a class by the name of the data."""
    market = market_series.make_market(generator("formulas"), BARS)
    series = {
        "random": market,
        "ties": market_series.with_ties(market),
        "flat": market_series.with_flat_prices(market),
        "quiet": market_series.with_quiet_stretches(market),
        "jumps": _with_jumps(market),
        "small": market_series.with_small_prices(market),
        "large": _with_large_values(market),
        "zero-volume": market_series.with_no_volume(market),
        "nan": market_series.with_value(market, inputs, NAN_BARS, np.nan),
        "nan-one-input": market_series.with_value_in_one(
            market, inputs, np.nan
        ),
        "short": {key: values[:4] for key, values in market.items()},
    }
    return {
        name: [data[key] for key in inputs] for name, data in series.items()
    }
