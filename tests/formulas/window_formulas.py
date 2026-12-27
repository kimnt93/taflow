"""Statistics of a window, worked out again from its bars at each bar."""

from __future__ import annotations

import math
from collections.abc import Callable

NAN = math.nan
Row = list[float]


def _windows(
    formula: Callable[..., float], bars: int, *series: Row
) -> list[float]:
    """Apply a formula to the last bars; none while the window is not full.

    A window with a value that is no number has no result.
    """
    results = []
    for end in range(1, len(series[0]) + 1):
        window = [values[max(0, end - bars) : end] for values in series]
        complete = end >= bars and all(
            math.isfinite(x) for values in window for x in values
        )
        results.append(formula(*window) if complete else NAN)
    return results


def _mean(values: Row) -> float:
    return math.fsum(values) / len(values)


def _products(xs: Row, ys: Row) -> float:
    """Return the sum of the products of the deviations from the means."""
    mean_x, mean_y = _mean(xs), _mean(ys)
    return math.fsum((x - mean_x) * (y - mean_y) for x, y in zip(xs, ys))


def _is_flat(values: Row) -> bool:
    return min(values) == max(values)


def _changes(values: Row) -> Row:
    return [after - before for before, after in zip(values, values[1:])]


def _log_returns(prices: Row) -> Row:
    return [math.log(after / before) for before, after in zip(prices, prices[1:])]


def _quantile(values: Row, share: float) -> float:
    """Definition 7 of Hyndman and Fan: linear between the closest ranks."""
    ordered = sorted(values)
    rank = (len(ordered) - 1) * share
    below = math.floor(rank)
    above = min(below + 1, len(ordered) - 1)
    return ordered[below] + (rank - below) * (ordered[above] - ordered[below])


# --- order statistics ------------------------------------------------------


def rolling_percentile(
    values: Row, timeperiod: int = 14, percentile: float = 50.0
) -> Row:
    return _windows(lambda w: _quantile(w, percentile / 100), timeperiod, values)


def rolling_winsorize(
    values: Row, timeperiod: int = 14, lower: float = 0.05, upper: float = 0.95
) -> Row:
    def clipped(window: Row) -> float:
        low, high = _quantile(window, lower), _quantile(window, upper)
        return min(max(window[-1], low), high)

    return _windows(clipped, timeperiod, values)


def rolling_rank(values: Row, timeperiod: int = 14) -> Row:
    """Rank of the last value over the length of the window.

    Equal values all have the highest of their ranks, as with `method="max"` of
    pandas.
    """

    def rank(window: Row) -> float:
        return sum(x <= window[-1] for x in window) / len(window)

    return _windows(rank, timeperiod, values)


def rolling_mode(values: Row, timeperiod: int = 14) -> Row:
    """Take the most frequent value; the one seen first in the window on a tie."""

    def mode(window: Row) -> float:
        most = max(window.count(x) for x in window)
        return next(x for x in window if window.count(x) == most)

    return _windows(mode, timeperiod, values)


def rolling_entropy(values: Row, timeperiod: int = 20) -> Row:
    """Shannon: -sum p log p, where p is the share of each distinct value."""

    def entropy(window: Row) -> float:
        shares = [window.count(x) / len(window) for x in set(window)]
        return -math.fsum(p * math.log(p) for p in shares)

    return _windows(entropy, timeperiod, values)


# --- weighted means --------------------------------------------------------


def decay_linear(values: Row, timeperiod: int = 30) -> Row:
    """Weights d, d - 1, ..., 1 from the last bar back, that sum up to 1."""

    def mean(window: Row) -> float:
        weights = range(1, len(window) + 1)
        return math.fsum(w * x for w, x in zip(weights, window)) / sum(weights)

    return _windows(mean, timeperiod, values)


def average_dollar_volume(
    close: Row, volume: Row, timeperiod: int = 20
) -> Row:
    def mean(prices: Row, volumes: Row) -> float:
        return _mean([p * v for p, v in zip(prices, volumes)])

    return _windows(mean, timeperiod, close, volume)


def _exponential(
    formula: Callable[[Row, list[Row]], float], span: int, *series: Row
) -> Row:
    """Apply a formula to the weights of pandas with `adjust=False` and all bars.

    The bar i back has the weight alpha (1 - alpha)^i, and the first bar
    (1 - alpha)^i.
    """
    alpha = 2 / (span + 1)
    results = []
    for end in range(1, len(series[0]) + 1):
        past = [values[:end] for values in series]
        weights = [alpha * (1 - alpha) ** i for i in range(end - 1)]
        weights = [(1 - alpha) ** (end - 1), *reversed(weights)]
        seen = all(math.isfinite(x) for values in past for x in values)
        results.append(formula(weights, past) if seen else NAN)
    return results


def _weighted_products(weights: Row, xs: Row, ys: Row) -> float:
    total = math.fsum(weights)
    mean_x = math.fsum(w * x for w, x in zip(weights, xs)) / total
    mean_y = math.fsum(w * y for w, y in zip(weights, ys)) / total
    return (
        math.fsum(
            w * (x - mean_x) * (y - mean_y) for w, x, y in zip(weights, xs, ys)
        )
        / total
    )


def weighted_sum(values: Row, timeperiod: int = 14) -> Row:
    """Weights (1 - alpha)^i, those of pandas with `adjust=True`."""
    decay = 1 - 2 / (timeperiod + 1)
    results = []
    for end in range(1, len(values) + 1):
        past = values[:end]
        seen = all(map(math.isfinite, past))
        terms = (decay**i * x for i, x in enumerate(reversed(past)))
        results.append(math.fsum(terms) if seen else NAN)
    return results


def weighted_variance(values: Row, timeperiod: int = 14) -> Row:
    return _exponential(
        lambda w, s: _weighted_products(w, s[0], s[0]), timeperiod, values
    )


def weighted_deviation(values: Row, timeperiod: int = 14) -> Row:
    return [
        math.sqrt(x) if x == x else NAN
        for x in weighted_variance(values, timeperiod)
    ]


def weighted_covariance(left: Row, right: Row, timeperiod: int = 14) -> Row:
    return _exponential(
        lambda w, s: _weighted_products(w, *s), timeperiod, left, right
    )


def weighted_correlation(left: Row, right: Row, timeperiod: int = 14) -> Row:
    def correlation(weights: Row, series: list[Row]) -> float:
        xs, ys = series
        if _is_flat(xs) or _is_flat(ys):
            return 0.0
        return _weighted_products(weights, xs, ys) / math.sqrt(
            _weighted_products(weights, xs, xs)
            * _weighted_products(weights, ys, ys)
        )

    return _exponential(correlation, timeperiod, left, right)


# --- regression ------------------------------------------------------------


def _slope(xs: Row, ys: Row) -> float:
    """Least squares of y on x and a constant."""
    return _products(xs, ys) / _products(xs, xs)


def hedge_ratio(x: Row, y: Row, timeperiod: int = 20) -> Row:
    return _windows(
        lambda xs, ys: 0.0 if _is_flat(xs) else _slope(xs, ys), timeperiod, x, y
    )


def spread_z_score(x: Row, y: Row, timeperiod: int = 20) -> Row:
    def score(xs: Row, ys: Row) -> float:
        slope = 0.0 if _is_flat(xs) else _slope(xs, ys)
        spreads = [b - slope * a for a, b in zip(xs, ys)]
        variance = _products(spreads, spreads) / len(spreads)
        if variance <= 0:
            return 0.0
        return (spreads[-1] - _mean(spreads)) / math.sqrt(variance)

    return _windows(score, timeperiod, x, y)


def coefficient_of_determination(x: Row, y: Row, period: int = 20) -> Row:
    """1 - (squares left by the line) / (squares about the mean)."""

    def explained(xs: Row, ys: Row) -> float:
        if _is_flat(xs) or _is_flat(ys):
            return 0.0
        slope = _slope(xs, ys)
        start = _mean(ys) - slope * _mean(xs)
        left = math.fsum((b - start - slope * a) ** 2 for a, b in zip(xs, ys))
        return 1 - left / _products(ys, ys)

    return _windows(explained, period, x, y)


def half_life(price: Row, timeperiod: int = 20) -> Row:
    """-ln 2 / slope of the change on the price before it."""

    def life(window: Row) -> float:
        before = window[:-1]
        if _is_flat(before):
            return NAN
        slope = _slope(before, _changes(window))
        return -math.log(2) / slope if slope < 0 else NAN

    return _windows(life, timeperiod + 1, price)


def roll_spread(price: Row, timeperiod: int = 20) -> Row:
    """2 sqrt(-cov) of each change with the change before it.

    The window has `timeperiod` pairs of changes, and the covariance is that of a
    sample.
    """

    def spread(window: Row) -> float:
        changes = _changes(window)
        now, before = changes[1:], changes[:-1]
        covariance = _products(now, before) / (len(now) - 1)
        return 2 * math.sqrt(max(0.0, -covariance))

    return _windows(spread, timeperiod + 2, price)


def projection_bands(high: Row, low: Row, period: int = 20) -> tuple[Row, Row]:
    """Widner's bands: the highs and the lows, moved along their regression lines
    to the last bar.
    """

    def moved(window: Row) -> Row:
        last = len(window) - 1
        rise = _slope([float(i) for i in range(len(window))], window)
        return [x + rise * (last - i) for i, x in enumerate(window)]

    return (
        _windows(lambda w: max(moved(w)), period, high),
        _windows(lambda w: min(moved(w)), period, low),
    )


def projection_center(values: Row, period: int = 20, center: str = "bands") -> Row:
    """The middle of the bands of one series, or its mean."""
    if center == "mean":
        return _windows(_mean, period, values)
    upper, lower = projection_bands(values, values, period)
    return [(top + bottom) / 2 for top, bottom in zip(upper, lower)]


# --- volatility and long memory --------------------------------------------


PERCENT_A_YEAR = 100 * math.sqrt(252)


def close_to_close(close: Row, timeperiod: int = 20) -> Row:
    """Deviation of the last log returns, as a percentage for a year of 252 bars.

    The squares are divided by the number of returns, not by one less.
    """

    def deviation(window: Row) -> float:
        returns = _log_returns(window)
        return PERCENT_A_YEAR * math.sqrt(
            _products(returns, returns) / len(returns)
        )

    return _windows(deviation, timeperiod + 1, close)


def garman_klass_yang_zhang(
    opened: Row, high: Row, low: Row, close: Row, timeperiod: int = 20
) -> Row:
    def deviation(o: Row, h: Row, lows: Row, c: Row) -> float:
        terms = [
            math.log(o[i] / c[i - 1]) ** 2
            + math.log(h[i] / lows[i]) ** 2 / 2
            - (2 * math.log(2) - 1) * math.log(c[i] / o[i]) ** 2
            for i in range(1, len(o))
        ]
        mean = _mean(terms)
        return PERCENT_A_YEAR * math.sqrt(mean) if mean >= 0 else NAN

    return _windows(deviation, timeperiod + 1, opened, high, low, close)


def _rescaled_range(returns: Row) -> float:
    """Equations 2 to 5 of the paper, for one stretch of returns."""
    mean = _mean(returns)
    sums = [
        math.fsum(x - mean for x in returns[: k + 1])
        for k in range(len(returns))
    ]
    deviation = math.sqrt(_products(returns, returns) / len(returns))
    return (max(sums) - min(sums)) / deviation if deviation else 0.0


def fractal_dimension(
    prices: Row, timeperiod: int = 20, rescaled_range_of: str = "returns"
) -> Row:
    """2 - H, with H the slope of log(R/S) on log(n) for n and for n / 2.

    The paper takes R/S of the log returns. With "prices" it is taken of the
    prices themselves. H is held between 0 and 1. A half without a range is left
    out, and without any range H is 1/2.
    """

    def dimension(window: Row) -> float:
        of_prices = rescaled_range_of == "prices"
        returns = window if of_prices else _log_returns(window)
        half = len(returns) // 2
        whole = _rescaled_range(returns)
        halves = returns[:half], returns[half : 2 * half]
        parts = [part for part in map(_rescaled_range, halves) if part > 0]
        if whole <= 0 or not parts:
            return 1.5
        slope = math.log(whole / _mean(parts)) / math.log(len(returns) / half)
        return 2 - min(max(slope, 0.0), 1.0)

    bars = timeperiod + (rescaled_range_of == "returns")
    return _windows(dimension, bars, prices)


# --- equity ----------------------------------------------------------------


def _largest_drawdown(equity: Row) -> float:
    """Return the largest loss from a peak to a later value, over the peak."""
    return max(
        (peak - later) / peak
        for i, peak in enumerate(equity)
        for later in equity[i:]
    )


def calmar(equity: Row, timeperiod: int = 14, basis: str = "fraction") -> Row:
    def ratio(window: Row) -> float:
        worst = _largest_drawdown(window)
        if worst <= 0:
            return 0.0
        if basis == "absolute":
            return _mean(window) / worst
        returns = [b / a - 1 for a, b in zip(window, window[1:])]
        return _mean(returns) / worst if returns else 0.0

    return _windows(ratio, timeperiod, equity)


def recovery_factor(
    equity: Row, timeperiod: int = 14, basis: str = "fraction"
) -> Row:
    def factor(window: Row) -> float:
        worst = _largest_drawdown(window)
        gain = window[-1] - window[0]
        if worst <= 0:
            return 0.0
        return gain / worst / (1 if basis == "absolute" else window[0])

    return _windows(factor, timeperiod, equity)


# --- ranges ----------------------------------------------------------------


def ichimoku(
    high: Row,
    low: Row,
    close: Row,
    tenkan: int = 9,
    kijun: int = 26,
    senkou: int = 52,
) -> tuple[Row, ...]:
    """The five lines, each at the bar whose prices it is made of."""

    def middle(period: int) -> Row:
        return _windows(lambda h, lo: (max(h) + min(lo)) / 2, period, high, low)

    conversion, base = middle(tenkan), middle(kijun)
    leading = [(a + b) / 2 for a, b in zip(conversion, base)]
    return conversion, base, leading, middle(senkou), list(close)


def _all_so_far(formula: Callable[[Row], float], bars: int, values: Row) -> Row:
    """Apply a formula to the last bars, also while there are fewer."""
    windows = (
        values[max(0, end - bars) : end] for end in range(1, len(values) + 1)
    )
    return [
        formula(w) if all(map(math.isfinite, w)) else NAN for w in windows
    ]


FIBONACCI = (0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0)


def fibonacci_retracement(close: Row, window: int = 120) -> tuple[Row, ...]:
    return tuple(
        _all_so_far(
            lambda w: max(w) - (max(w) - min(w)) * ratio, window, close
        )
        for ratio in FIBONACCI
    )


def premium_discount(close: Row, window: int = 20) -> tuple[Row, Row]:
    """Above the middle of the range is a premium, below it a discount."""
    middle = _all_so_far(lambda w: (max(w) + min(w)) / 2, window, close)
    zone = [
        0.0 if m != m or c == m else 1.0 if c > m else -1.0
        for c, m in zip(close, middle)
    ]
    return zone, middle


def fractional_difference(
    values: Row, d: float = 0.5, threshold: float = 1e-5
) -> Row:
    """Weights (-1)^k d (d-1) ... (d-k+1) / k!, those of the size of the
    threshold or more."""
    weights = []
    while True:
        k = len(weights)
        weight = math.prod((i - d) / (i + 1) for i in range(k))
        if abs(weight) < threshold:
            break
        weights.append(weight)
    return _windows(
        lambda w: math.fsum(a * x for a, x in zip(weights, reversed(w))),
        len(weights),
        values,
    )
