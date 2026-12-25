"""The made-up market series that every indicator class runs on.

Only the generator uses it: the tests take the series from the archive.
"""

from __future__ import annotations

import inspect

import numpy as np

BARS = 600
# With this seed and the planted bars every class gives a signal, so also every
# candle pattern and every chart pattern. A test of the archive checks it.
SEED = 1619

# The series for an argument whose name is not the name of a series.
ARGUMENTS = {
    "input": "close",
    "values": "close",
    "prices": "close",
    "price": "close",
    "equity": "close",
    "input0": "close",
    "left": "close",
    "x": "close",
    "a": "close",
    "input1": "benchmark",
    "right": "benchmark",
    "y": "benchmark",
    "b": "benchmark",
    "asset": "returns",
    "dependent": "returns",
    "predictor": "benchmark_returns",
}
# Classes that need other numbers than prices to say anything.
CLASSES = {
    "signed": (
        "InverseFisherTransform",
        "MathAbs",
        "MathAsinh",
        "MathAtan",
        "MathCos",
        "MathCosh",
        "MathCot",
        "MathExp",
        "MathSign",
        "MathSin",
        "MathSinh",
        "MathTan",
        "MathTanh",
        "SignedPower",
    ),
    "unit": ("MathAcos", "MathAsin", "MathAtanh"),
    "growth": ("CumulativeProduct",),
    "returns": (
        "RollingAlpha",
        "RollingConditionalValueAtRisk",
        "RollingGainLossRatio",
        "RollingInformationRatio",
        "RollingKellyCriterion",
        "RollingOmegaRatio",
        "RollingPairwiseBeta",
        "RollingProfitFactor",
        "RollingSharpe",
        "RollingSortino",
        "RollingTreynorRatio",
        "RollingValueAtRisk",
        "RollingVarianceRatio",
    ),
}
# The default window of the first is longer than the series. The second gives
# no signal in 0.1.2 with its default `swing_length` of 5.
PARAMETERS = {
    "FracDiff": {"threshold": 0.01},
    "BreakOfStructureChangeOfCharacter": {"swing_length": 1},
}


# Rare candle patterns: open, high, low and close from the previous close.
PLANTED_CANDLES = (
    # abandoned baby
    ((0, 0, -3.1, -3), (-4, -3.8, -4.2, -4), (-3.3, -0.4, -3.4, -0.5)),
    # breakaway
    (
        (0, 0.1, -3.1, -3),
        (-3.6, -3.5, -4.4, -4.2),
        (-4.3, -4, -5, -4.8),
        (-4.9, -4.7, -5.7, -5.5),
        (-5.4, -3.2, -5.5, -3.3),
    ),
    # concealing baby swallow
    (
        (0, 0, -1, -1),
        (-1, -1, -2, -2),
        (-2.3, -1.9, -2.9, -2.8),
        (-1.8, -1.8, -3, -3),
    ),
    # counterattack
    ((0, 0.1, -3.1, -3), (-6, -2.9, -6.1, -3)),
    # kicking
    ((0, 0, -2.5, -2.5), (0.6, 3.5, 0.6, 3.5)),
    # ladder bottom
    (
        (0, 0.1, -2.1, -2),
        (-1, -0.9, -3.1, -3),
        (-2, -1.9, -4.1, -4),
        (-3.5, -2.8, -4.6, -4.5),
        (-3.2, -0.9, -3.3, -1),
    ),
    # mat hold
    (
        (0, 4.1, -0.1, 4),
        (4.6, 4.7, 4.2, 4.3),
        (4.2, 4.3, 3.7, 3.8),
        (4, 4.1, 3.5, 3.6),
        (3.8, 6.1, 3.7, 6),
    ),
    # rising three methods
    (
        (0, 4.2, -0.1, 4),
        (3.6, 3.7, 3.1, 3.2),
        (3.2, 3.3, 2.7, 2.8),
        (2.8, 2.9, 2.3, 2.4),
        (2.6, 6.1, 2.5, 6),
    ),
    # three stars in the south
    ((0, 0, -6.5, -3), (-1, -0.9, -7, -2.5), (-2.5, -2.5, -2.8, -2.8)),
    # upside gap two crows
    ((0, 3.1, -0.1, 3), (4, 4.1, 3.5, 3.6), (4.4, 4.5, 3.2, 3.3)),
    # tasuki gap
    ((0, 1.1, -0.1, 1), (1.6, 2.7, 1.5, 2.6), (2.2, 2.3, 1.1, 1.2)),
    # upside gap three methods
    ((0, 2.1, -0.1, 2), (2.5, 3.6, 2.4, 3.5), (3, 3.1, 0.9, 1)),
)
# The turning points of bat, butterfly, cypher, crab, gartley and shark. Each
# row starts with a rise, so that the next point is a turning point as well.
PLANTED_SWINGS = (
    *(108, 100, 124, 113.2, 121.2, 102.8),
    *(112, 100, 120, 104, 116, 92),
    *(104, 96, 110, 103, 120.8, 101.3),
    *(110, 100, 120, 108, 117.6, 88),
    *(100, 92, 116, 101.1, 111.1, 97),
    *(108, 100, 112, 95.6, 126.8, 100, 110),
)
SWING_BARS = 3


def make_candles(rng: np.random.Generator) -> dict[str, np.ndarray]:
    """Draw candles of distinct shapes, so that candle patterns occur."""
    swings = len(PLANTED_SWINGS) * SWING_BARS
    drawn = BARS - swings
    body = rng.choice(
        [0.0, 0.05, 0.4, 1.0, 2.5], drawn, p=[0.08, 0.07, 0.25, 0.25, 0.35]
    ) * rng.uniform(0.9, 1.1, drawn)
    upper, lower = rng.choice(
        [0.0, 0.05, 0.5, 2.0], (2, drawn), p=[0.35, 0.3, 0.2, 0.15]
    ) * rng.uniform(0.8, 1.2, (2, drawn))
    step = rng.choice([-1.2, -0.4, 0.0, 0.4, 1.2], drawn)
    inside = rng.random(drawn) < 0.4
    share = rng.uniform(0.1, 0.9, drawn)
    trend = np.repeat(rng.choice([-0.3, 0.0, 0.3], drawn // 10 + 1), 10)
    luck = rng.random(drawn)
    planted = {
        40 * (place + 1): shape for place, shape in enumerate(PLANTED_CANDLES)
    }
    candles = [(100.0, 100.5, 99.5, 100.2)]
    while len(candles) < drawn:
        bar = len(candles)
        before, _, _, close = candles[-1]
        if bar in planted:
            candles += [
                tuple(close + offset for offset in offsets)
                for offsets in planted[bar]
            ]
            continue
        move = (before - close) * share[bar] if inside[bar] else step[bar]
        start = close + move
        rises = luck[bar] < 0.5 + trend[bar] - (close - 100) / 60
        end = start + (body[bar] if rises else -body[bar])
        high = max(start, end) + upper[bar]
        low = min(start, end) - lower[bar]
        candles.append((start, high, low, end))
    for level in PLANTED_SWINGS:
        close = candles[-1][3]
        for end in np.linspace(close, level, SWING_BARS + 1)[1:]:
            start = candles[-1][3]
            candles.append((start, max(start, end), min(start, end), end))
    table = np.array(candles).round(2)
    return dict(zip(("open", "high", "low", "close"), table.T))


def make_series(seed: int = SEED) -> dict[str, np.ndarray]:
    """Draw every input series; prices have two decimals, as in a market."""
    rng = np.random.default_rng(seed)
    series = make_candles(rng)
    close = series["close"]
    returns = np.diff(close, prepend=100.0) / 100.0
    benchmark_returns = 0.6 * returns + rng.normal(0.0, 0.008, BARS)
    hour = 3_600_000_000_000
    counts = {
        name: rng.integers(low, high, BARS).astype(np.float64)
        for name, low, high in (
            ("volume", 100_000, 1_000_000),
            ("advancers", 50, 400),
            ("decliners", 50, 400),
            ("advancing_volume", 10_000, 90_000),
            ("declining_volume", 10_000, 90_000),
            ("new_highs", 0, 40),
            ("new_lows", 0, 40),
            ("on_buy_signal_count", 100, 400),
            ("above_moving_average_count", 100, 400),
            ("periods", 2, 31),
            ("position", -1, 2),
        )
    }
    return {
        **series,
        **counts,
        "benchmark": (100.0 * (1.0 + benchmark_returns.cumsum())).round(2),
        "returns": returns,
        "benchmark_returns": benchmark_returns,
        "change": np.diff(close, prepend=100.0),
        "growth": 1.0 + returns,
        "signed": (close - 100.0) / 10.0,
        "unit": rng.uniform(-0.99, 0.99, BARS).round(4),
        "universe_size": np.full(BARS, 500.0),
        "timestamp": 1_700_000_000_000_000_000 + hour * np.arange(BARS),
        "new_session": np.arange(BARS) % 24 == 0,
        "anchor": np.arange(BARS) % 64 == 0,
        "condition": rng.random(BARS) < 0.15,
        "entry": rng.random(BARS) < 0.1,
        "exit": rng.random(BARS) < 0.1,
    }


def series_names(cls: type) -> list[str]:
    """Return the names of the input series of a class, in order."""
    name = cls.__name__
    if name == "ActiveZoneList":
        return ["high", "low", "close"]
    if name == "Crossover":
        # The close never crosses above the benchmark.
        return ["close", "open"]
    kind = next((key for key, names in CLASSES.items() if name in names), None)
    chosen = []
    _self, *arguments = inspect.signature(cls.extend).parameters.values()
    for argument in arguments:
        if argument.default is not argument.empty:
            continue
        key = argument.name.strip("_")
        key = ARGUMENTS.get(key, key)
        if kind and key == "benchmark":
            key = "benchmark_returns"
        elif kind:
            key = kind
        chosen.append(key)
    return chosen
