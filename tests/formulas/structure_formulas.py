"""Swings and what is built from them, looked up again in all bars at each bar.

A swing of length L is known L bars after it, so its bar `t` is confirmed at bar
`t + L`. No result uses a later bar.
"""

from __future__ import annotations

import math
from itertools import groupby

NAN = math.nan
Row = list[float]
Swing = tuple[int, float]


def _swing(high: Row, low: Row, bar: int, length: int) -> Swing | None:
    """The swing that this bar confirms: 1 or -1, and its price.

    No bar within `length` of it has a higher high, or a lower low. A bar that
    is both is no swing.
    """
    centre = bar - length
    if centre < length:
        return None
    around = range(centre - length, bar + 1)
    is_high = all(high[t] <= high[centre] for t in around)
    is_low = all(low[t] >= low[centre] for t in around)
    if is_high == is_low:
        return None
    return (1, high[centre]) if is_high else (-1, low[centre])


def _swings(high: Row, low: Row, length: int) -> list[Swing | None]:
    return [_swing(high, low, bar, length) for bar in range(len(high))]


def _columns(rows: list[tuple[float, ...]], width: int) -> tuple[Row, ...]:
    return tuple(list(c) for c in zip(*rows)) if rows else ([],) * width


def _latest(
    swings: list[Swing | None], bar: int, kind: int
) -> tuple[int, float] | None:
    """The last swing of a kind known at a bar: when it was known, its price."""
    return next(
        (
            (t, swing[1])
            for t in range(bar, -1, -1)
            if (swing := swings[t]) and swing[0] == kind
        ),
        None,
    )


def swing_high_low(
    high: Row, low: Row, swing_length: int = 5
) -> tuple[Row, ...]:
    """Kind and price of the swing confirmed at a bar, and the bars since one."""
    swings = _swings(high, low, swing_length)
    rows = []
    for bar, swing in enumerate(swings):
        kind, price = swing or (NAN, NAN)
        known = [t for t in range(bar + 1) if swings[t]]
        rows.append((kind, price, bar - known[-1] if known else NAN))
    return _columns(rows, 3)


def _retraced(leg: tuple[int, float, float], close: float) -> float:
    kind, top, bottom = leg
    if not top > bottom:
        return NAN
    way = top - close if kind > 0 else close - bottom
    return max(0.0, way / (top - bottom) * 100)


def retracements(
    high: Row, low: Row, close: Row, swing_length: int = 5
) -> tuple[Row, ...]:
    """Part of the leg that the close has gone back, now and at most.

    The leg runs between the last known swing and the last known one of the
    other kind.
    """
    swings = _swings(high, low, swing_length)
    rows = []
    for bar in range(len(high)):
        ends = [_latest(swings, bar, kind) for kind in (1, -1)]
        if None in ends:
            rows.append((NAN,) * 3)
            continue
        (top_at, top), (bottom_at, bottom) = ends
        leg = (1 if top_at > bottom_at else -1, top, bottom)
        parts = [
            _retraced(leg, close[t])
            for t in range(max(top_at, bottom_at), bar + 1)
        ]
        most = NAN if math.isnan(parts[-1]) else max(parts)
        rows.append((float(leg[0]), parts[-1], most))
    return _columns(rows, 3)


def _wilder_range(
    high: Row, low: Row, close: Row, bar: int, period: int
) -> float:
    """Wilder's average true range, with the weights of its recursion written out.

    The first one, at bar `period`, is the mean of the first `period` ranges.
    """
    if bar < period:
        return NAN
    ranges = [
        max(high[t], close[t - 1]) - min(low[t], close[t - 1])
        for t in range(1, bar + 1)
    ]
    keep = 1 - 1 / period
    later = ranges[period:]
    start = math.fsum(ranges[:period]) / period * keep ** len(later)
    return start + math.fsum(
        x * keep**i / period for i, x in enumerate(reversed(later))
    )


def equal_highs_lows(
    high: Row,
    low: Row,
    close: Row,
    eq_len: int = 3,
    atr_period: int = 200,
    eq_threshold: float = 0.1,
) -> tuple[Row, ...]:
    """A swing nearer than a part of the true range to the one of its kind before."""
    swings = _swings(high, low, eq_len)
    rows = []
    for bar, swing in enumerate(swings):
        row = (NAN, NAN, NAN)
        before = swing and _latest(swings, bar - 1, swing[0])
        if swing and before:
            near = eq_threshold * _wilder_range(
                high, low, close, bar, atr_period
            )
            if abs(swing[1] - before[1]) < near:
                row = (
                    1.0 if swing[0] > 0 else NAN,
                    1.0 if swing[0] < 0 else NAN,
                    swing[1],
                )
        rows.append(row)
    return _columns(rows, 3)


def order_block(
    high: Row,
    low: Row,
    close: Row,
    volume: Row,
    swing_length: int = 50,
    internal_length: int = 5,
    atr_period: int = 200,
    threshold: float = 2.0,
    block: str = "candle",
) -> tuple[Row, ...]:
    """The candle from which a move starts that breaks the structure.

    The move breaks it at the bar that confirms an inner swing beyond the last swing
    of the structure, or beyond the last break after that one. It starts at the last
    inner swing of the other kind. With "leg" the block is the whole move, with the
    volume and the range of the bar that confirms its start.
    """
    inner = _swings(high, low, internal_length)
    outer = _swings(high, low, swing_length)
    levels: dict[int, float] = {}
    waiting: list[tuple[int, float, float]] = []
    rows = []
    for bar, swing in enumerate(inner):
        event = (NAN,) * 4
        if swing:
            side, price = swing
            start = _latest(inner, bar, -side)
            if start and side in levels and (price - levels[side]) * side > 0:
                known, origin = start
                candle = known - internal_length if block == "candle" else known
                reach = threshold * _wilder_range(high, low, close, candle, atr_period)
                if not high[candle] - low[candle] >= reach:
                    levels[side] = price
                    top, bottom = max(origin, price), min(origin, price)
                    if block == "candle":
                        top, bottom = high[candle], low[candle]
                    waiting.append((side, top, bottom))
                    event = (float(side), top, bottom, volume[candle])
        if outer[bar]:
            levels[outer[bar][0]] = outer[bar][1]
        crossed = [
            zone
            for zone in waiting
            if (low[bar] <= zone[2] if zone[0] > 0 else high[bar] >= zone[1])
        ]
        waiting = [zone for zone in waiting if zone not in crossed]
        rows.append((*event, float(crossed[-1][0]) if crossed else NAN))
    return _columns(rows, 5)


def _structure(
    swings: list[Swing | None], bar: int, structure_from: str
) -> tuple[int, int, float] | None:
    """The four points at a bar that make a structure, if they do.

    They are a low, a high, a higher low and a higher high, or the opposite.
    Returned are the number of runs of swings, the direction and the price of
    the second point.
    """
    if structure_from == "bars":
        points = swings[max(0, bar - 3) : bar + 1]
        if len(points) < 4 or None in points:
            return None
        number = bar
    else:
        known = [swing for swing in swings[: bar + 1] if swing]
        points = [
            max(run, key=lambda swing: swing[0] * swing[1])
            for _, run in groupby(known, key=lambda swing: swing[0])
        ]
        number = len(points)
        points = points[-4:]
    kinds = [kind for kind, _ in points]
    if kinds not in ([1, -1, 1, -1], [-1, 1, -1, 1]):
        return None
    side = kinds[-1]
    first, second, third, fourth = (price for _, price in points)
    if (third - first) * side > 0 and (fourth - second) * side > 0:
        return number, side, second
    return None


def break_of_structure(
    high: Row,
    low: Row,
    close: Row,
    swing_length: int = 5,
    structure_from: str = "swings",
) -> tuple[Row, ...]:
    """New structures, those against the last break, their level, and the break."""
    swings = _swings(high, low, swing_length)
    found = [_structure(swings, t, structure_from) for t in range(len(high))]
    numbers = [s[0] if s else None for s in found]
    new = [
        s[1:] if swings[t] and s and s[0] not in numbers[:t] else None
        for t, s in enumerate(found)
    ]
    rows = []
    waiting: tuple[int, float] | None = None
    trend = 0
    for t, price in enumerate(close):
        broken = None
        if waiting and (price - waiting[1]) * waiting[0] > 0:
            broken, trend, waiting = waiting, waiting[0], None
        event = new[t]
        waiting = event or waiting
        turned = event and trend not in (0, event[0])
        shown = event or broken
        rows.append(
            (
                float(event[0]) if event else NAN,
                float(event[0]) if turned else NAN,
                shown[1] if shown else NAN,
                float(broken[0]) if broken else NAN,
            )
        )
    return _columns(rows, 4)


def liquidity(
    high: Row,
    low: Row,
    swing_length: int = 50,
    range_percent: float = 0.01,
) -> tuple[Row, ...]:
    """Swings of one kind near one price, and the bar that reaches that price.

    A swing joins the nearest group of its kind that is within the given part
    of the price of the group, the older one on a tie, or starts a group. The
    price of a group is its outermost swing. Two swings make a pool. A bar that
    reaches the price of a pool takes it away.
    """
    groups: list[dict[str, float]] = []
    rows = []
    for bar, swing in enumerate(_swings(high, low, swing_length)):
        kind = level = swept = NAN
        if swing:
            side, price = swing
            near = [
                group
                for group in groups
                if group["side"] == side
                and abs(group["price"] - price) <= range_percent * group["price"]
            ]
            if near:
                # `min` keeps the first of equals, which is the older one.
                group = min(near, key=lambda g: abs(g["price"] - price))
                group["swings"] += 1
                group["price"] = side * max(side * group["price"], side * price)
                kind, level = float(side), group["price"]
            else:
                groups.append({"side": side, "price": price, "swings": 1})
        for side, edge in ((1, high[bar]), (-1, low[bar])):
            for group in list(groups):
                is_pool = group["side"] == side and group["swings"] > 1
                if is_pool and (edge - group["price"]) * side >= 0:
                    swept, level = float(side), group["price"]
                    groups.remove(group)
        rows.append((kind, level, swept))
    return _columns(rows, 3)
