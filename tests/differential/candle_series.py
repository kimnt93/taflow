"""Candles whose prices have two decimals, as on an exchange.

Equal prices, bodies without shadows and sizes that are exactly the average
are common here and almost never happen in prices with all their digits. They
decide the edge of nearly every condition of a candle pattern.
"""

from __future__ import annotations

import numpy as np

# Sizes in cents: none, tiny, small, middle, long.
BODIES = (0, 1, 4, 20, 90)
SHADOWS = (0, 1, 3, 25, 80)
START = 10_000
PLANT_EVERY = 11
# Patterns too rare to wait for: open, high, low and close of each bar, in
# cents from the close before the pattern.
RARE = {
    "abandoned baby": (
        (0, 0, -310, -300),
        (-400, -380, -420, -400),
        (-330, -40, -340, -50),
    ),
    "breakaway": (
        (0, 10, -310, -300),
        (-360, -350, -440, -420),
        (-430, -400, -500, -480),
        (-490, -470, -570, -550),
        (-540, -320, -550, -330),
    ),
    "concealing baby swallow": (
        (0, 0, -100, -100),
        (-100, -100, -200, -200),
        (-230, -190, -290, -280),
        (-180, -180, -300, -300),
    ),
    "counter attack": ((0, 10, -310, -300), (-600, -290, -610, -300)),
    "in neck": ((0, 10, -310, -300), (-400, -290, -410, -298)),
    "kicking": ((0, 0, -250, -250), (60, 350, 60, 350)),
    "ladder bottom": (
        (0, 10, -210, -200),
        (-100, -90, -310, -300),
        (-200, -190, -410, -400),
        (-350, -280, -460, -450),
        (-320, -90, -330, -100),
    ),
    "mat hold": (
        (0, 410, -10, 400),
        (460, 470, 420, 430),
        (420, 430, 370, 380),
        (400, 410, 350, 360),
        (380, 610, 370, 600),
    ),
    "on neck": ((0, 10, -310, -300), (-400, -300, -410, -310)),
    "piercing": ((0, 10, -310, -300), (-400, -90, -410, -100)),
    "rising three methods": (
        (0, 420, -10, 400),
        (360, 370, 310, 320),
        (320, 330, 270, 280),
        (280, 290, 230, 240),
        (260, 610, 250, 600),
    ),
    "stick sandwich": (
        (0, 10, -310, -300),
        (-280, -90, -285, -100),
        (-50, -40, -310, -300),
    ),
    "three line strike": (
        (0, 110, -10, 100),
        (50, 210, 40, 200),
        (150, 310, 140, 300),
        (350, 360, -60, -50),
    ),
    "three stars in the south": (
        (0, 0, -650, -300),
        (-100, -90, -700, -250),
        (-250, -250, -280, -280),
    ),
    "three stars in the south, higher low": (
        (0, 0, -650, -300),
        (-100, -90, -600, -250),
        (-250, -250, -280, -280),
    ),
    "thrusting": ((0, 10, -310, -300), (-400, -190, -410, -200)),
    "two crows": (
        (0, 310, -10, 300),
        (400, 410, 350, 360),
        (390, 400, 140, 150),
    ),
    "unique three river": (
        (0, 10, -310, -300),
        (-100, -90, -400, -200),
        (-300, -240, -310, -250),
    ),
    "upside gap three methods": (
        (0, 310, -10, 300),
        (400, 610, 390, 600),
        (500, 510, 90, 150),
    ),
    "upside gap two crows": (
        (0, 310, -10, 300),
        (400, 410, 350, 360),
        (440, 450, 320, 330),
    ),
}
Bar = tuple[int, int, int, int]
# Turning points X, A, B, C and D of patterns that a random walk does not
# make: X is 0, A is 1, and the legs between them have the ratios.
HARMONIC = {
    "bat": (0.0, 1.0, 0.55, 0.82, 0.115),
    "butterfly": (0.0, 1.0, 0.2, 0.68, -0.4),
    "crab": (0.0, 1.0, 0.5, 0.925, -0.6),
    "cypher": (0.0, 1.0, 0.5, 1.75, 0.376),
    "gartley": (0.0, 1.0, 0.382, 0.76, 0.214),
    "shark": (0.0, 1.0, -0.3, 2.17, 0.0),
}
LEG_BARS = 4


def _draws(rng: np.random.Generator, bars: int) -> list[tuple[int, ...]]:
    """Draw every choice of every bar at once: one by one is slow."""
    beside = rng.choice([0, 0, 0, 1, -1, 5, -5, 60, -60], bars)
    sizes = rng.choice(BODIES, bars) + rng.integers(0, 2, bars)
    shadows = rng.choice(SHADOWS, (2, bars))
    kinds = rng.integers(0, 6, bars)
    same_size, same_colour, colour = rng.integers(0, 2, (3, bars))
    # One body in ten ends exactly where the last one began or ended.
    ends = rng.integers(0, 20, bars)
    columns = (kinds, beside, sizes, same_size, same_colour, colour, ends)
    return list(zip(*(c.tolist() for c in (*columns, *shadows))))


def _next_bar(before: Bar, draws: tuple[int, ...]) -> Bar:
    """Return the bar after `before`, near it, so that patterns form."""
    kind, beside, size, same_size, same_colour, colour, end, up, down = draws
    opened, high, low, close = before
    edges = (opened, close, close, high, low, (opened + close) // 2)
    start = edges[kind] + beside
    if same_size:
        size = abs(close - opened)
    rises = close >= opened if same_colour else bool(colour)
    if abs(start - START) > START // 4:
        rises = start < START
    stop = start + (size if rises else -size)
    if end < 2:
        stop = (opened, close)[end]
    return (start, max(start, stop) + up, min(start, stop) - down, stop)


def make_candles(rng: np.random.Generator, bars: int) -> dict[str, np.ndarray]:
    """Draw candles and plant the rare patterns, each up and down."""
    shapes = [*RARE.values()]
    draws = _draws(rng, bars)
    candles: list[Bar] = [(START, START + 5, START - 5, START + 2)]
    while len(candles) < bars:
        bar = len(candles)
        if bar % PLANT_EVERY:
            candles.append(_next_bar(candles[-1], draws[bar]))
            continue
        # In turn, so that a series of any seed has each of them equally often.
        turn, upwards = divmod(bar // PLANT_EVERY, 2)
        shape = shapes[turn % len(shapes)]
        close, sign = candles[-1][3], 1 if upwards else -1
        for offsets in shape:
            opened, high, low, end = (close + sign * part for part in offsets)
            candles.append((opened, max(high, low), min(high, low), end))
    cents = np.array(candles[:bars], dtype=np.float64)
    return dict(zip(("open", "high", "low", "close"), (cents / 100.0).T))


def make_harmonic_patterns() -> dict[str, np.ndarray]:
    """Draw every harmonic pattern twice, first upwards, then downwards."""
    turns = []
    for points in HARMONIC.values():
        turns += [100.0 + 20.0 * point for point in points]
        turns += [130.0 - 20.0 * point for point in points]
    turns += turns
    ends = LEG_BARS * np.arange(len(turns))
    close = np.interp(np.arange(ends[-1] + 1), ends, turns)
    opened = np.append(close[0], close[:-1])
    high = np.maximum(opened, close) + 0.1
    low = np.minimum(opened, close) - 0.1
    return {"open": opened, "high": high, "low": low, "close": close}
