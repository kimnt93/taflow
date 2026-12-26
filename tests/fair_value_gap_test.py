import numpy as np
import pandas as pd
import pytest
from smartmoneyconcepts import smc

from taflow import FairValueGap

NAN = float("nan")


def test_fair_value_gap_lifecycle_and_reset():
    state = FairValueGap()
    state.extend([10.0, 10.5], [11.0, 12.0], [9.0, 10.0], [10.5, 11.5])
    assert len(state) == 2
    assert len(state.compute()) == 4
    state.reset()
    assert state.value is None


def candles(seed, bars=60):
    """Open, high, low and close in quarters of a point, with a trend."""
    rng = np.random.default_rng(seed)
    trend = rng.integers(-3, 4)
    start = 400 + np.cumsum(rng.integers(-4, 5, bars)) + trend * np.arange(bars)
    end = start + 2 * trend + rng.integers(-3, 4, bars)
    high = np.maximum(start, end) + rng.integers(0, 3, bars)
    low = np.minimum(start, end) - rng.integers(0, 3, bars)
    return tuple(column / 4.0 for column in (start, high, low, end))


def smartmoneyconcepts_gaps(open_, high, low, close):
    """The gaps of the library, each on the bar that completes it.

    It writes a gap on the middle bar and the bar that fills it beside it.
    """
    frame = pd.DataFrame({"open": open_, "high": high, "low": low, "close": close})
    found = smc.fvg(frame.assign(volume=1.0), join_consecutive=False)
    mitigated = np.full(len(frame), NAN)
    filled = found[found["MitigatedIndex"] > 0]
    mitigated[filled["MitigatedIndex"].astype(int)] = filled["FVG"]
    gaps = (found[name].shift(1).to_numpy() for name in ("FVG", "Top", "Bottom"))
    return (*gaps, mitigated)


def feed_every_way(series):
    """Return the history of each way to feed the class."""
    state, ticked, chunked = FairValueGap(), FairValueGap(), FairValueGap()
    ways = {"at once": state.extend(*series).compute()}
    rows = [ticked.append(*bar).value for bar in zip(*series)]
    ways["value"] = tuple(np.array(rows).T)
    ways["bar by bar"] = ticked.compute()
    for start in range(0, len(series[0]), 2):
        chunked.extend(*(column[start : start + 2] for column in series))
    ways["in pairs"] = chunked.compute()
    ways["after a reset"] = state.reset().extend(*series).compute()
    return ways


def test_two_bars_are_no_gap():
    bars = np.array([(10, 11, 9, 10.5), (13, 15, 12, 14)])
    for way, result in feed_every_way(tuple(bars.T)).items():
        np.testing.assert_array_equal(result, np.full((4, 2), NAN), err_msg=way)


def test_no_gap_of_two_bars_is_kept():
    # The third bar falls to 11, which would fill a gap of the first two bars. The last
    # one rises to 9 and fills the gap from 12 to 8.
    bars = [
        (10, 11, 9, 10.5),
        (13, 15, 12, 14),
        (13, 13, 11, 11.5),
        (7, 8, 6, 7),
        (4, 5, 3, 4),
        (8, 9, 7, 8),
    ]
    series = tuple(np.array(bars, dtype=float).T)
    signal, top, bottom, mitigated = FairValueGap().extend(*series).compute()
    np.testing.assert_array_equal(signal, [NAN, NAN, NAN, -1, NAN, NAN])
    np.testing.assert_array_equal(top, [NAN, NAN, NAN, 12, NAN, NAN])
    np.testing.assert_array_equal(bottom, [NAN, NAN, NAN, 8, NAN, NAN])
    np.testing.assert_array_equal(mitigated, [NAN, NAN, NAN, NAN, NAN, -1])


@pytest.mark.parametrize("bars", [1, 2, 3, 60])
def test_the_gaps_are_those_of_smartmoneyconcepts(bars):
    gaps_on_the_third_bar = 0
    for seed in range(40):
        series = candles(seed, bars)
        expected = smartmoneyconcepts_gaps(*series)
        gaps_on_the_third_bar += not np.isnan(expected[0][2:3]).all()
        for way, result in feed_every_way(series).items():
            np.testing.assert_array_equal(
                result, expected, err_msg=f"{way}, seed {seed}"
            )
    assert gaps_on_the_third_bar > 0 or bars < 3
