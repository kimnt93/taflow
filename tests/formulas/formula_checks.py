"""Which formula each class is compared with, and with which parameters."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from types import MappingProxyType
from typing import Any, NamedTuple

from tests.formulas import pointwise_formulas as pointwise
from tests.formulas import session_formulas as session
from tests.formulas import signal_formulas as signal
from tests.formulas import structure_formulas as structure
from tests.formulas import window_formulas as window

NO_DATA: Mapping[str, str] = MappingProxyType({})


class Check(NamedTuple):
    """A formula, and the parameters that it and the class are given."""

    formula: Callable[..., Any]
    parameters: tuple[dict[str, Any], ...] = ({},)
    # Of a square root of a difference: its error is the root of the usual one.
    rtol: float = 1e-8
    atol: float = 1e-10
    # The class has a result again when a missing value has left its window.
    forgets: bool = False
    # Data without a result to compare, and the reason.
    left_out: Mapping[str, str] = NO_DATA


def _periods(name: str, *periods: int, **others: Any) -> tuple[dict[str, Any], ...]:
    """The default and some shorter or longer windows."""
    return (others, *({name: period, **others} for period in periods))



def _both(
    keyword: str, *values: str, of: tuple[dict[str, Any], ...] = ({},)
) -> tuple[dict[str, Any], ...]:
    """Each parameter set with every definition that a keyword selects."""
    return tuple({**one, keyword: value} for value in values for one in of)


CHECKS = {
    # Values of one bar and of all bars so far.
    "MathAbs": Check(pointwise.absolute, forgets=True),
    "MathAcosh": Check(pointwise.inverse_cosh, forgets=True),
    "MathAsinh": Check(pointwise.inverse_sinh, forgets=True),
    "MathAtanh": Check(pointwise.inverse_tanh, forgets=True),
    "MathCbrt": Check(pointwise.cube_root, forgets=True),
    "MathCot": Check(pointwise.cotangent, forgets=True),
    "MathDegrees": Check(pointwise.degrees, forgets=True),
    "MathRadians": Check(pointwise.radians, forgets=True),
    "MathLog1p": Check(pointwise.natural_log_of_one_more, forgets=True),
    "SignedPower": Check(
        pointwise.signed_power, ({}, {"exponent": 0.5}, {"exponent": 3.0}), forgets=True
    ),
    "CumulativeSum": Check(pointwise.cumulative_sum),
    "CumulativeProduct": Check(pointwise.cumulative_product),
    "CumulativeMaximum": Check(pointwise.cumulative_maximum),
    "CumulativeMinimum": Check(pointwise.cumulative_minimum),
    "CumulativeCount": Check(pointwise.cumulative_count),
    "Drawdown": Check(pointwise.drawdown),
    # Order statistics.
    "RollingPercentile": Check(
        window.rolling_percentile,
        (
            {},
            {"timeperiod": 5, "percentile": 10.0},
            {"timeperiod": 2, "percentile": 90.0},
        ),
    ),
    "RollingWinsorize": Check(
        window.rolling_winsorize, ({}, {"timeperiod": 5, "lower": 0.2, "upper": 0.7})
    ),
    "RollingRank": Check(window.rolling_rank, _periods("timeperiod", 3, 30)),
    "TimeSeriesRank": Check(window.rolling_rank, _periods("timeperiod", 3, 30)),
    "RollingMode": Check(window.rolling_mode, _periods("timeperiod", 3, 30)),
    "RollingEntropy": Check(window.rolling_entropy, _periods("timeperiod", 3, 30)),
    # Weighted means.
    "DecayLinear": Check(window.decay_linear, _periods("timeperiod", 3, 10)),
    "AverageDailyDollarValue": Check(
        window.average_dollar_volume, _periods("timeperiod", 3, 30)
    ),
    "ExponentiallyWeightedSum": Check(
        window.weighted_sum, _periods("timeperiod", 3, 30)
    ),
    "ExponentiallyWeightedVariance": Check(
        window.weighted_variance, _periods("timeperiod", 3, 30)
    ),
    "ExponentiallyWeightedStandardDeviation": Check(
        window.weighted_deviation, _periods("timeperiod", 3, 30)
    ),
    "ExponentiallyWeightedCovariance": Check(
        window.weighted_covariance, _periods("timeperiod", 3, 30)
    ),
    "ExponentiallyWeightedCorrelation": Check(
        window.weighted_correlation, _periods("timeperiod", 3, 30)
    ),
    # Regression.
    "HedgeRatio": Check(window.hedge_ratio, _periods("timeperiod", 3, 7)),
    "SpreadZScore": Check(window.spread_z_score, _periods("timeperiod", 4, 7)),
    "RollingCoefficientOfDetermination": Check(
        window.coefficient_of_determination, _periods("period", 4, 7)
    ),
    "OrnsteinUhlenbeckHalfLife": Check(window.half_life, _periods("timeperiod", 5, 30)),
    "RollSpread": Check(window.roll_spread, _periods("timeperiod", 6, 30), atol=1e-6),
    # Volatility and long memory.
    "CloseToCloseSigma": Check(
        window.close_to_close, _periods("timeperiod", 3, 30), atol=1e-6
    ),
    "GarmanKlassYangZhang": Check(
        window.garman_klass_yang_zhang, _periods("timeperiod", 3, 30), atol=1e-6
    ),
    "FractalDimension": Check(
        window.fractal_dimension,
        _both(
            "rescaled_range_of",
            "returns",
            "prices",
            of=_periods("timeperiod", 5, 8, 30),
        ),
        left_out={"quiet": "rounding decides on the range of a still half of prices"},
    ),
    "ProjectionBands": Check(
        window.projection_center,
        _both("center", "bands", "mean", of=_periods("period", 2, 5, 40)),
    ),
    # Equity.
    "RollingCalmar": Check(
        window.calmar,
        (
            *_periods("timeperiod", 4, 30, basis="fraction"),
            *_periods("timeperiod", 4, 30, basis="absolute"),
        ),
    ),
    "RollingRecoveryFactor": Check(
        window.recovery_factor,
        (
            *_periods("timeperiod", 4, 30, basis="fraction"),
            *_periods("timeperiod", 4, 30, basis="absolute"),
        ),
    ),
    # Ranges.
    "Ichimoku": Check(window.ichimoku, ({}, {"tenkan": 2, "kijun": 5, "senkou": 9})),
    "FibonacciRetracement": Check(
        window.fibonacci_retracement, _periods("window", 5, 30)
    ),
    "PremiumDiscount": Check(window.premium_discount, _periods("window", 5, 50)),
    "FracDiff": Check(
        window.fractional_difference,
        ({"threshold": 0.01}, {"d": 1.4, "threshold": 0.001}, {"d": 1.0}),
    ),
    # Events and what is known since one.
    "Cross": Check(signal.cross),
    "Crossover": Check(signal.crossover),
    "Crossunder": Check(signal.crossunder),
    "Rising": Check(signal.rising, _periods("timeperiod", 3, 14)),
    "Falling": Check(signal.falling, _periods("timeperiod", 3, 14)),
    "HigherHigh": Check(signal.higher_high),
    "LowerLow": Check(signal.lower_low),
    "InsideBar": Check(signal.inside_bar),
    "OutsideBar": Check(signal.outside_bar),
    "GapUp": Check(signal.gap_up),
    "GapDown": Check(signal.gap_down),
    "BarsSince": Check(
        signal.bars_since, ({"before_first": "nan"}, {"before_first": "zero"})
    ),
    "HighestSince": Check(
        signal.highest_since, _both("before_first", "nan", "start")
    ),
    "LowestSince": Check(signal.lowest_since, _both("before_first", "nan", "start")),
    "ValueWhen": Check(signal.value_when),
    "Lag": Check(signal.lag, _periods("timeperiod", 4, 30), forgets=True),
    "SignalDelay": Check(signal.lag, _periods("timeperiod", 4, 30), forgets=True),
    "PositionHold": Check(signal.position_hold),
    "EntryExit": Check(signal.entry_exit),
    "CumulativeSumControlChart": Check(
        signal.cusum_events, ({}, {"threshold": 2.5}, {"threshold": 0.3})
    ),
    # Sessions.
    "SessionExtrema": Check(session.session_extrema),
    "PreviousHighLow": Check(session.previous_high_low),
    "PivotPoints": Check(session.pivot_points),
    "OpeningRange": Check(session.opening_range, _periods("bars", 1, 5)),
    "AnchoredVolumeWeightedAveragePrice": Check(
        session.anchored_average_price,
        ({}, {"standard_deviation_multiplier": 2.0}),
        rtol=1e-7,
    ),
    "SessionVolumeLevels": Check(
        session.volume_levels,
        (
            {"bin_size": 1.0},
            {"bin_size": 0.5, "value_area": 0.4},
            {"bin_size": None},
            {"bin_size": None, "bins": 5, "value_area": 0.4},
        ),
        left_out={"large": "a bin of the size of a price would be one of billions"},
    ),
    "SmoothedTrendChannel": Check(
        session.smoothed_trend_channel, _periods("length", 3, 30)
    ),
    # Swings.
    "SwingHighLow": Check(structure.swing_high_low, _periods("swing_length", 1, 3)),
    "Retracements": Check(structure.retracements, _periods("swing_length", 1, 2)),
    "EqualHighsLows": Check(
        structure.equal_highs_lows,
        (
            {"atr_period": 14},
            {"eq_len": 2, "atr_period": 10, "eq_threshold": 0.5},
            {"eq_len": 1, "atr_period": 3, "eq_threshold": 1.0},
        ),
    ),
    "OrderBlock": Check(
        structure.order_block,
        _both(
            "block",
            "candle",
            "leg",
            of=(
                {"swing_length": 5, "internal_length": 2, "atr_period": 14},
                {
                    "swing_length": 2,
                    "internal_length": 1,
                    "atr_period": 5,
                    "threshold": 1.2,
                },
            ),
        ),
    ),
    "Liquidity": Check(
        structure.liquidity,
        (
            {},
            {"swing_length": 2},
            {"swing_length": 5},
            {"swing_length": 3, "range_percent": 0.03},
        ),
    ),
    "BreakOfStructureChangeOfCharacter": Check(
        structure.break_of_structure,
        tuple(
            {"swing_length": length, "structure_from": points}
            for points in ("swings", "bars")
            for length in (1, 2, 5)
        ),
    ),
}
