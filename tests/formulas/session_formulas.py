"""Levels of a session, worked out from all its bars at each bar.

A true flag starts a session at that bar.
"""

from __future__ import annotations

import math
from collections.abc import Iterator

NAN = math.nan
Row = list[float]


def _sessions(flags: list[bool]) -> Iterator[tuple[int, int]]:
    """Give each bar the first bar of its session; the first bar starts one."""
    first = 0
    for bar, starts in enumerate(flags):
        first = bar if starts else first
        yield first, bar


def _previous(flags: list[bool], first: int) -> slice | None:
    """Return the bars of the session before the one that starts at `first`."""
    if first == 0:
        return None
    before = first - 1
    while before > 0 and not flags[before]:
        before -= 1
    return slice(before, first)


def _columns(rows: list[tuple[float, ...]], width: int) -> tuple[Row, ...]:
    return tuple(list(c) for c in zip(*rows)) if rows else ([],) * width


def session_extrema(
    new_session: list[bool], high: Row, low: Row
) -> tuple[Row, ...]:
    rows = [
        (max(high[first : bar + 1]), min(low[first : bar + 1]))
        for first, bar in _sessions(new_session)
    ]
    return _columns(rows, 2)


def previous_high_low(
    new_session: list[bool], high: Row, low: Row
) -> tuple[Row, ...]:
    """High and low of the session before, and 1 where a bar is beyond them.

    Any other bar has no number there.
    """
    rows = []
    for first, bar in _sessions(new_session):
        before = _previous(new_session, first)
        if before is None:
            rows.append((NAN,) * 4)
            continue
        top, bottom = max(high[before]), min(low[before])
        rows.append(
            (
                top,
                bottom,
                1.0 if high[bar] > top else NAN,
                1.0 if low[bar] < bottom else NAN,
            )
        )
    return _columns(rows, 4)


def pivot_points(
    high: Row, low: Row, close: Row, anchor: list[bool]
) -> tuple[Row, ...]:
    """Pivot, R1, S1, S2 and R2 of the session before."""
    rows = []
    for first, _bar in _sessions(anchor):
        before = _previous(anchor, first)
        if before is None:
            rows.append((NAN,) * 5)
            continue
        h, lo, c = max(high[before]), min(low[before]), close[before][-1]
        pivot = (h + lo + c) / 3
        rows.append(
            (
                pivot,
                2 * pivot - lo,
                2 * pivot - h,
                pivot - (h - lo),
                pivot + (h - lo),
            )
        )
    return _columns(rows, 5)


def opening_range(
    high: Row, low: Row, close: Row, anchor: list[bool], bars: int = 30
) -> tuple[Row, ...]:
    """The range of the first bars of a session, and the side of a later close."""
    rows = []
    for first, bar in _sessions(anchor):
        end = min(bar + 1, first + bars)
        top, bottom = max(high[first:end]), min(low[first:end])
        outside = (close[bar] > top) - (close[bar] < bottom)
        rows.append((top, bottom, float(outside if bar >= first + bars else 0)))
    return _columns(rows, 3)


def anchored_average_price(
    high: Row,
    low: Row,
    close: Row,
    volume: Row,
    anchor: list[bool],
    standard_deviation_multiplier: float = 1.0,
) -> tuple[Row, ...]:
    """Mean typical price by volume, and its deviation by volume around it."""
    rows = []
    for first, bar in _sessions(anchor):
        span = range(first, bar + 1)
        prices = [(high[t] + low[t] + close[t]) / 3 for t in span]
        volumes = [volume[t] for t in span]
        total = math.fsum(volumes)
        if not total > 0:
            rows.append((NAN,) * 3)
            continue
        mean = math.fsum(p * v for p, v in zip(prices, volumes)) / total
        spread = math.fsum(
            v * (p - mean) ** 2 for p, v in zip(prices, volumes)
        )
        width = standard_deviation_multiplier * math.sqrt(spread / total)
        rows.append((mean, mean + width, mean - width))
    return _columns(rows, 3)


def _value_area(
    booked: dict[int, float], value_area: float, lowest: int, highest: int
) -> tuple[int, int, int]:
    """The bin with the most volume, and the last bins that hold the share.

    The lowest bin wins a tie. The area grows by the next bin above or below,
    the one with more volume, and down on a tie.
    """
    total = math.fsum(booked.values())
    most = max(booked.values())
    top = bottom = peak = min(k for k, v in booked.items() if v == most)
    held = most
    while held < value_area * total * (1 - 1e-12):
        above, below = booked.get(top + 1, 0.0), booked.get(bottom - 1, 0.0)
        if (above > below and top < highest) or bottom == lowest:
            top, held = top + 1, held + above
        else:
            bottom, held = bottom - 1, held + below
    return peak, top, bottom


def _counts(close: float, volume: float) -> bool:
    return math.isfinite(close) and math.isfinite(volume) and volume > 0


def volume_levels(
    high: Row,
    low: Row,
    close: Row,
    volume: Row,
    anchor: list[bool],
    bin_size: float | None = 1.0,
    value_area: float = 0.7,
    bins: int = 24,
) -> tuple[Row, ...]:
    """The price with the most volume, and the prices around it that hold a
    share of all volume. All volume of a bar is at its close.

    Without a `bin_size` the range of the first bar of a session has `bins` bins
    that start at the low of the session, and move with it. Without volume the
    levels are then those of the lowest bin.
    """
    rows = []
    for first, bar in _sessions(anchor):
        booked: dict[int, float] = {}
        size, start = bin_size, 0.0
        if bin_size is None:
            size = (high[first] - low[first]) / bins
        for t in range(first, bar + 1):
            if bin_size is None:
                start = min(low[first : t + 1])
            if not _counts(close[t], volume[t]):
                continue
            place = math.floor((close[t] - start) / size) if size > 0 else 0
            if bin_size is None:
                place = min(max(place, 0), bins - 1)
            booked[place] = math.fsum([booked.get(place, 0.0), volume[t]])
        if bin_size is None:
            edges = 0, bins - 1
            booked = booked or {0: 0.0}
        elif booked:
            edges = min(booked), max(booked)
        else:
            rows.append((NAN,) * 3)
            continue
        area = _value_area(booked, value_area, *edges)
        rows.append(tuple(start + (k + 0.5) * size for k in area))
    return _columns(rows, 3)


def smoothed_trend_channel(
    high: Row, low: Row, close: Row, length: int = 10
) -> tuple[Row, Row]:
    """The means of the highs and of the lows, which change places when the
    close leaves the channel.
    """
    lower, upper = [], []
    below = False
    for end in range(1, len(close) + 1):
        if end < length:
            lower.append(NAN)
            upper.append(NAN)
            continue
        mean_high = math.fsum(high[end - length : end]) / length
        mean_low = math.fsum(low[end - length : end]) / length
        if close[end - 1] > mean_high:
            below = False
        elif close[end - 1] < mean_low:
            below = True
        lower.append(mean_high if below else mean_low)
        upper.append(mean_low if below else mean_high)
    return lower, upper
