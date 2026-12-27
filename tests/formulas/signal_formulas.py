"""Events and what is known since one, read from the start at each bar."""

from __future__ import annotations

import math
from collections.abc import Callable

NAN = math.nan
Row = list[float]


def _flags(
    rule: Callable[[int], bool], bars: int, first: float, skipped: int = 1
) -> Row:
    """Ask a rule about each bar, and give `first` where it has no past."""
    return [
        first if bar < skipped else float(rule(bar)) for bar in range(bars)
    ]


# --- crossings, as the Pine reference defines them -------------------------


def _is_over(a: Row, b: Row, bar: int) -> bool:
    return a[bar] > b[bar] and a[bar - 1] <= b[bar - 1]


def crossover(left: Row, right: Row) -> Row:
    return _flags(lambda t: _is_over(left, right, t), len(left), 0.0)


def crossunder(left: Row, right: Row) -> Row:
    return _flags(lambda t: _is_over(right, left, t), len(left), 0.0)


def cross(left: Row, right: Row) -> Row:
    return _flags(
        lambda t: _is_over(left, right, t) or _is_over(right, left, t),
        len(left),
        0.0,
    )


def rising(values: Row, timeperiod: int = 1) -> Row:
    """Tell whether the value is above the one `timeperiod` bars back.

    That is `increasing` of pandas-ta with `strict=False`. In Pine it must be above
    each of the values between, too.
    """
    return _flags(
        lambda t: values[t] > values[t - timeperiod], len(values), NAN, timeperiod
    )


def falling(values: Row, timeperiod: int = 1) -> Row:
    return _flags(
        lambda t: values[t] < values[t - timeperiod], len(values), NAN, timeperiod
    )


# --- a bar and the one before it -------------------------------------------


def higher_high(high: Row, low: Row) -> Row:
    return _flags(lambda t: high[t] > high[t - 1], len(high), NAN)


def lower_low(high: Row, low: Row) -> Row:
    return _flags(lambda t: low[t] < low[t - 1], len(low), NAN)


def inside_bar(high: Row, low: Row) -> Row:
    return _flags(
        lambda t: high[t] < high[t - 1] and low[t] > low[t - 1], len(high), NAN
    )


def outside_bar(high: Row, low: Row) -> Row:
    return _flags(
        lambda t: high[t] > high[t - 1] and low[t] < low[t - 1], len(high), NAN
    )


def gap_up(high: Row, low: Row) -> Row:
    return _flags(lambda t: high[t - 1] < low[t], len(high), NAN)


def gap_down(high: Row, low: Row) -> Row:
    return _flags(lambda t: low[t - 1] > high[t], len(high), NAN)


# --- since a condition -----------------------------------------------------


def _last_true(condition: list[bool], bar: int) -> int | None:
    return next((t for t in range(bar, -1, -1) if condition[t]), None)


def bars_since(condition: list[bool], before_first: str = "nan") -> Row:
    counts = []
    for bar in range(len(condition)):
        last = _last_true(condition, bar)
        if last is None:
            counts.append(NAN if before_first == "nan" else float(bar))
        else:
            counts.append(float(bar - last))
    return counts


def value_when(condition: list[bool], values: Row) -> Row:
    lasts = [_last_true(condition, bar) for bar in range(len(values))]
    return [NAN if last is None else values[last] for last in lasts]


def _extreme_since(pick: Callable[[Row], float]) -> Callable[..., Row]:
    def every_bar(
        condition: list[bool], values: Row, before_first: str = "nan"
    ) -> Row:
        """Largest or smallest value since the last true condition.

        Before the first one there is none; with "start" it is the one since the
        first bar.
        """
        extremes = []
        for bar in range(len(values)):
            last = _last_true(condition, bar)
            if last is None and before_first == "start":
                last = 0
            span = [] if last is None else values[last : bar + 1]
            has_none = not span or any(map(math.isnan, span))
            extremes.append(NAN if has_none else pick(span))
        return extremes

    return every_bar


highest_since = _extreme_since(max)
lowest_since = _extreme_since(min)


def lag(values: Row, timeperiod: int = 1) -> Row:
    return [
        values[bar - timeperiod] if bar >= timeperiod else NAN
        for bar in range(len(values))
    ]


# --- positions -------------------------------------------------------------


def position_hold(position: Row) -> Row:
    """Return the last position that is not 0, and 0 before the first one."""
    return [
        next((p for p in reversed(position[: bar + 1]) if p != 0), 0.0)
        for bar in range(len(position))
    ]


def entry_exit(entry: list[bool], leave: list[bool]) -> Row:
    """An entry alone sets 1 and an exit alone -1; 0 before the first one."""
    held = []
    for bar in range(len(entry)):
        signals = [
            1.0 if entry[t] else -1.0
            for t in range(bar + 1)
            if entry[t] != leave[t]
        ]
        held.append(signals[-1] if signals else 0.0)
    return held


def cusum_events(change: Row, threshold: float = 1.0) -> Row:
    """Give 1 or -1 where one of two sums passes the threshold.

    Each sum starts again at 0 after its own event. It is the largest total of
    the changes up to this bar, for any start after that event, and never below
    0; the one for losses is the same with the signs turned round.
    """
    starts = {1.0: 0, -1.0: 0}
    events = []
    for bar in range(len(change)):
        event = 0.0
        for sign in (-1.0, 1.0):
            sums = [
                math.fsum(sign * x for x in change[start : bar + 1])
                for start in range(starts[sign], bar + 1)
            ]
            if event == 0.0 and max(sums) > threshold:
                event = sign
                starts[sign] = bar + 1
        events.append(event)
    return events
