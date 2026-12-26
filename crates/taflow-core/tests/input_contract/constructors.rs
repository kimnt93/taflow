//! Every constructor with parameters, and what each parameter takes.
//!
//! `source.rs` compares this table with the source, so a new parameter cannot be
//! left out.

use taflow::indicators::*;
use taflow::{MaType, TaResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The size of a buffer or a loop, or a number of bars.
    Size,
    /// Refuses both infinities.
    Float,
    /// Takes positive infinity.
    FloatOrInfinity,
    /// Takes both infinities.
    FloatOrInfinities,
    /// An offset from UTC in minutes.
    Minutes,
    /// The number of a moving-average type.
    Average,
}

/// The argument of a parameter; a constructor uses the field of its kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Argument {
    Size(usize),
    Float(f64),
    Whole(i32),
}

pub struct Parameter {
    /// The name in an error, which is also the name in Python.
    pub name: &'static str,
    pub kind: Kind,
    pub usual: Argument,
}

pub struct Constructor {
    /// The class and the function, such as `Aroon::new`.
    pub name: &'static str,
    pub parameters: Vec<Parameter>,
    /// Makes the state and drops it.
    pub make: fn(&[Argument]) -> TaResult<()>,
}

impl Constructor {
    pub fn usual(&self) -> Vec<Argument> {
        self.parameters.iter().map(|each| each.usual).collect()
    }
}

macro_rules! kind {
    (size) => {
        Kind::Size
    };
    (float) => {
        Kind::Float
    };
    (float_or_infinity) => {
        Kind::FloatOrInfinity
    };
    (float_or_infinities) => {
        Kind::FloatOrInfinities
    };
    (minutes) => {
        Kind::Minutes
    };
    (average) => {
        Kind::Average
    };
}

macro_rules! argument {
    (size, $value:tt) => {
        Argument::Size($value)
    };
    (minutes, $value:tt) => {
        Argument::Whole($value)
    };
    (average, $value:tt) => {
        Argument::Whole($value)
    };
    ($float:ident, $value:tt) => {
        Argument::Float($value)
    };
}

macro_rules! passed {
    (average, $value:expr) => {
        MaType::try_from($value)?
    };
    ($kind:ident, $value:expr) => {
        $value
    };
}

macro_rules! constructors {
    ($($class:ident :: $function:ident($($name:ident: $kind:ident = $usual:tt),*);)*) => {
        vec![$(
            Constructor {
                name: concat!(stringify!($class), "::", stringify!($function)),
                parameters: vec![$(Parameter {
                    name: stringify!($name),
                    kind: kind!($kind),
                    usual: argument!($kind, $usual),
                }),*],
                make: |arguments| {
                    let &[$(argument!($kind, $name)),*] = arguments else {
                        panic!("the kinds of the arguments")
                    };
                    $class::$function($(passed!($kind, $name)),*).map(drop)
                },
            }
        ),*]
    };
}

pub fn constructors() -> Vec<Constructor> {
    constructors! {
        AbsolutePriceOscillator::new(fastperiod: size = 12, slowperiod: size = 26, moving_average_type: average = 0);
        AccelerationBands::new(period: size = 20);
        AccumulationDistributionOscillator::new(fastperiod: size = 3, slowperiod: size = 10);
        ActiveZoneList::new(capacity: size = 64);
        Amihud::new(timeperiod: size = 20);
        AnchoredVolumeWeightedAveragePrice::new(standard_deviation_multiplier: float = 1.0);
        ArnaudLegouxMovingAverage::new(timeperiod: size = 10, offset: float = 0.85, sigma: float = 6.0);
        Aroon::new(timeperiod: size = 14);
        AroonOscillator::new(timeperiod: size = 14);
        AverageDailyDollarValue::new(timeperiod: size = 20);
        AverageDailyRange::new(period: size = 14, utc_offset_minutes: minutes = 0);
        AverageDirectionalIndex::new(period: size = 14);
        AverageDirectionalIndexRating::new(period: size = 14);
        AverageTrueRange::new(timeperiod: size = 14);
        AverageTrueRangeBands::new(period: size = 14, multiplier: float = 3.0);
        AwesomeOscillator::new(fast: size = 5, slow: size = 34);
        BetterVolume::new(period: size = 20);
        BollingerBands::new(period: size = 5, deviations_up: float_or_infinities = 2.0, deviations_down: float_or_infinities = 2.0, moving_average_type: average = 0);
        BreadthThrust::new(period: size = 10);
        BreakOfStructureChangeOfCharacter::new(swing_length: size = 5);
        CenterOfGravity::new(period: size = 10);
        ChaikinMoneyFlow::new(period: size = 20);
        ChaikinVolatility::new(timeperiod: size = 10, roc_period: size = 10);
        ChandeMomentumOscillator::new(timeperiod: size = 14);
        CloseToCloseSigma::new(timeperiod: size = 20);
        CommodityChannelIndex::new(timeperiod: size = 14);
        CumulativeSumControlChart::new(threshold: float_or_infinity = 1.0);
        DayOfWeekReturnProfile::new(utc_offset_minutes: minutes = 0);
        DecayLinear::new(timeperiod: size = 30);
        Decycler::new(period: size = 20);
        DecyclerOscillator::new(fast: size = 10, slow: size = 20);
        DemandIndex::new(timeperiod: size = 10);
        DetrendedPriceOscillator::new(period: size = 20);
        DirectionalMovementIndex::new(period: size = 14);
        Donchian::new(timeperiod: size = 20);
        DoubleBollingerBands::new(period: size = 20, inner_multiplier: float = 1.0, outer_multiplier: float = 2.0);
        DoubleExponentialMovingAverage::new(timeperiod: size = 30);
        EaseOfMovement::new(period: size = 14, divisor: float = 100_000_000.0);
        EhlersStochastic::new(period: size = 10);
        EmpiricalModeDecomposition::new(period: size = 20, fraction: float = 0.5);
        EqualHighsLows::new(eq_len: size = 3, atr_period: size = 200, eq_threshold: float = 0.1);
        EvenBetterSinewave::new(length: size = 40);
        ExponentialMovingAverage::new(timeperiod: size = 30);
        ExponentiallyWeightedCorrelation::new(timeperiod: size = 14);
        ExponentiallyWeightedCovariance::new(timeperiod: size = 14);
        ExponentiallyWeightedStandardDeviation::new(timeperiod: size = 14);
        ExponentiallyWeightedSum::new(timeperiod: size = 14);
        ExponentiallyWeightedVariance::new(timeperiod: size = 14);
        FairValueGap::with_max_zones(max_zones: size = 8);
        Falling::new(timeperiod: size = 1);
        FastStochasticOscillator::new(fast_k_period: size = 5, fast_d_period: size = 3, fast_d_average_type: average = 0);
        FibonacciRetracement::new(window: size = 120);
        FisherTransform::new(timeperiod: size = 10);
        ForceIndex::new(period: size = 13);
        FracDiff::new(d: float = 0.5, threshold: float_or_infinity = 1e-5);
        FractalDimension::new(timeperiod: size = 20);
        GarmanKlass::new(timeperiod: size = 20);
        GarmanKlassYangZhang::new(timeperiod: size = 20);
        HedgeRatio::new(timeperiod: size = 20);
        HighLowIndex::new(period: size = 10);
        HullMovingAverage::new(timeperiod: size = 10);
        Hurst::new(timeperiod: size = 20, chunks: size = 4);
        HurstChannel::new(period: size = 10, multiplier: float = 0.5);
        Ichimoku::new(tenkan: size = 9, kijun: size = 26, senkou: size = 52);
        InstantaneousTrendline::new(period: size = 10);
        IntradayMomentumIndex::new(timeperiod: size = 14);
        IntradayVolatilityProfile::new(buckets: size = 24, utc_offset_minutes: minutes = 0);
        InverseFisherTransform::new(scale: float_or_infinities = 1.0);
        JurikMovingAverage::new(length: size = 7, phase: float_or_infinities = 0.0);
        KalmanHedgeRatio::new(delta: float = 0.0001, observation_variance: float_or_infinity = 0.001);
        KaufmanAdaptiveMovingAverage::new(timeperiod: size = 30);
        KeltnerChannels::new(timeperiod: size = 20, multiplier: float_or_infinities = 2.0);
        KlingerVolumeOscillator::new(fast: size = 34, slow: size = 55, signal: size = 13);
        KnowSureThing::new(roc1: size = 10, roc2: size = 15, roc3: size = 20, roc4: size = 30, sma1: size = 10, sma2: size = 10, sma3: size = 10, sma4: size = 15, signal: size = 9);
        Lag::new(timeperiod: size = 1);
        LaguerreRelativeStrengthIndex::new(gamma: float = 0.5);
        LinearRegressionChannel::new(period: size = 20, multiplier: float = 2.0);
        Liquidity::new(swing_length: size = 50, range_percent: float = 0.01);
        LogReturn::new(timeperiod: size = 1);
        MassIndex::new(ema_period: size = 9, sum_period: size = 25);
        McGinleyDynamic::new(length: size = 10, c: float = 0.6);
        MedianChannel::new(period: size = 20, multiplier: float = 2.0);
        MesaAdaptiveMovingAverage::new(fastlimit: float = 0.5, slowlimit: float = 0.05);
        MinusDirectionalIndicator::new(timeperiod: size = 14);
        MinusDirectionalMovement::new(timeperiod: size = 14);
        Momentum::new(timeperiod: size = 14);
        MoneyFlowIndex::new(timeperiod: size = 14);
        MovingAverage::new(timeperiod: size = 30, matype: average = 0);
        MovingAverageConvergenceDivergence::new(fast_period: size = 12, slow_period: size = 26, signal_period: size = 9);
        MovingAverageConvergenceDivergenceExtended::new(fast_period: size = 12, fast_average_type: average = 1, slow_period: size = 26, slow_average_type: average = 1, signal_period: size = 9, signal_average_type: average = 1);
        MovingAverageConvergenceDivergenceFixed::new(signal_period: size = 9);
        MovingAverageEnvelope::new(period: size = 20, percent: float = 0.025);
        NormalizedAverageTrueRange::new(timeperiod: size = 14);
        OpeningRange::try_new(bars: size = 30);
        OrderBlock::new(swing_length: size = 50, internal_length: size = 5, atr_period: size = 200, threshold: float_or_infinity = 2.0);
        OrnsteinUhlenbeckHalfLife::new(timeperiod: size = 20);
        OvernightGap::new(utc_offset_minutes: minutes = 0);
        OvernightIntradayReturn::new(utc_offset_minutes: minutes = 0);
        ParabolicMovingAverageStop::new(length: size = 10, multiplier: float_or_infinities = 3.0);
        ParabolicSar::try_new(acceleration: float_or_infinities = 0.02, maximum: float_or_infinities = 0.2);
        ParabolicSarExtended::try_new(start_value: float_or_infinities = 0.0, offset_on_reverse: float_or_infinities = 0.0, acceleration_init_long: float_or_infinities = 0.02, acceleration_long: float_or_infinities = 0.02, acceleration_max_long: float_or_infinities = 0.2, acceleration_init_short: float_or_infinities = 0.02, acceleration_short: float_or_infinities = 0.02, acceleration_max_short: float_or_infinities = 0.2);
        Parkinson::new(timeperiod: size = 20);
        PercentagePriceOscillator::new(fastperiod: size = 12, slowperiod: size = 26, moving_average_type: average = 0);
        PlusDirectionalIndicator::new(timeperiod: size = 14);
        PlusDirectionalMovement::new(timeperiod: size = 14);
        PremiumDiscount::new(window: size = 20);
        ProjectionBands::new(period: size = 20);
        QuartileBands::new(period: size = 20);
        RateOfChange::new(timeperiod: size = 14);
        RateOfChangePercent::new(timeperiod: size = 14);
        RateOfChangeRatio::new(timeperiod: size = 14);
        RateOfChangeRatioPercent::new(timeperiod: size = 14);
        RelativeMomentumIndex::new(timeperiod: size = 14, momentum: size = 5);
        RelativeStrengthIndex::new(timeperiod: size = 14);
        Retracements::new(swing_length: size = 5);
        Rising::new(timeperiod: size = 1);
        RogersSatchell::new(timeperiod: size = 20);
        RollSpread::new(timeperiod: size = 20);
        RollingAlpha::new(timeperiod: size = 20);
        RollingAutocorr::new(timeperiod: size = 20);
        RollingAverageDeviation::new(timeperiod: size = 14);
        RollingAverageDrawdown::new(period: size = 14);
        RollingBeta::new(timeperiod: size = 20);
        RollingBetaNeutralSpread::new(period: size = 20);
        RollingCalmar::new(timeperiod: size = 14);
        RollingCoefficientOfDetermination::new(period: size = 20);
        RollingCointegration::new(period: size = 30, augmented_dickey_fuller_lags: size = 1);
        RollingConditionalValueAtRisk::new(timeperiod: size = 14, confidence: float = 0.95);
        RollingCorrelation::new(timeperiod: size = 20);
        RollingCovariance::new(timeperiod: size = 14);
        RollingEntropy::new(timeperiod: size = 20);
        RollingGainLossRatio::new(period: size = 14);
        RollingGrangerCausality::new(period: size = 60, lag: size = 1);
        RollingInformationRatio::new(timeperiod: size = 20);
        RollingInterquartileRange::new(timeperiod: size = 14);
        RollingKellyCriterion::new(timeperiod: size = 14);
        RollingKendallRankCorrelation::new(period: size = 20);
        RollingKurtosis::new(timeperiod: size = 14);
        RollingLeadLagCrossCorrelation::new(window: size = 20, max_lag: size = 10);
        RollingLinearRegression::new(timeperiod: size = 20);
        RollingLinearRegressionAngle::new(timeperiod: size = 20);
        RollingLinearRegressionIntercept::new(timeperiod: size = 20);
        RollingLinearRegressionSlope::new(timeperiod: size = 20);
        RollingMaximum::new(timeperiod: size = 14);
        RollingMaximumDrawdown::new(timeperiod: size = 14);
        RollingMaximumIndex::new(timeperiod: size = 14);
        RollingMedian::new(timeperiod: size = 14);
        RollingMedianAbsoluteDeviation::new(period: size = 20);
        RollingMidpoint::new(timeperiod: size = 14);
        RollingMidprice::new(timeperiod: size = 14);
        RollingMinMax::new(timeperiod: size = 20);
        RollingMinMaxIndex::new(timeperiod: size = 20);
        RollingMinimum::new(timeperiod: size = 14);
        RollingMinimumIndex::new(timeperiod: size = 14);
        RollingMode::new(timeperiod: size = 14);
        RollingOmegaRatio::new(timeperiod: size = 14, threshold: float_or_infinities = 0.0);
        RollingPainIndex::new(period: size = 14);
        RollingPairwiseBeta::new(period: size = 20);
        RollingPercentile::new(timeperiod: size = 14, percentile: float = 50.0);
        RollingProfitFactor::new(timeperiod: size = 14);
        RollingQuantile::new(timeperiod: size = 14, quantile: float = 0.5);
        RollingRank::new(timeperiod: size = 14);
        RollingRecoveryFactor::new(timeperiod: size = 14);
        RollingSharpe::new(timeperiod: size = 14);
        RollingSkew::new(timeperiod: size = 14);
        RollingSortino::new(timeperiod: size = 14);
        RollingSpearmanCorrelation::new(period: size = 20);
        RollingStandardDeviation::new(timeperiod: size = 14, nbdev: float_or_infinities = 1.0);
        RollingStandardError::new(period: size = 20);
        RollingSum::new(timeperiod: size = 30);
        RollingTimeSeriesForecast::new(timeperiod: size = 20);
        RollingTreynorRatio::new(timeperiod: size = 14);
        RollingValueAtRisk::new(timeperiod: size = 14, confidence: float = 0.95);
        RollingVariance::new(timeperiod: size = 14, nbdev: float_or_infinities = 1.0);
        RollingVarianceRatio::new(period: size = 60, q: size = 2);
        RollingVolumeWeightedAveragePrice::new(timeperiod: size = 20);
        RollingWinsorize::new(timeperiod: size = 14, lower: float = 0.05, upper: float = 0.95);
        RollingZScore::new(timeperiod: size = 14);
        RoofingFilter::new(low_period: size = 10, high_period: size = 48);
        SchaffTrendCycle::new(tclength: size = 10, fast: size = 12, slow: size = 26, factor: float = 0.5);
        SessionRange::new(utc_offset_minutes: minutes = 0);
        SessionVolumeLevels::new(bins: size = 24, value_area: float = 0.7);
        SessionVolumeLevels::with_bin_size(bin_size: float = 1.0, value_area: float = 0.7);
        SessionVolumeWeightedAveragePrice::new(utc_offset_minutes: minutes = 0);
        SignalDelay::new(timeperiod: size = 1);
        SignedPower::try_new(exponent: float_or_infinities = 2.0);
        SimpleMovingAverage::new(timeperiod: size = 30);
        SmoothedTrendChannel::new(length: size = 10);
        SpreadZScore::new(timeperiod: size = 20);
        Squeeze::new(bb_length: size = 20, bb_std: float_or_infinity = 2.0, kc_length: size = 20, kc_scalar: float_or_infinity = 1.5, mom_length: size = 12, mom_smooth: size = 6);
        SqueezePro::new(bb_length: size = 20, bb_std: float_or_infinity = 2.0, kc_length: size = 20, kc_scalar_wide: float_or_infinity = 2.0, kc_scalar_normal: float = 1.5, kc_scalar_narrow: float = 1.0, mom_length: size = 12, mom_smooth: size = 6);
        StandardErrorBands::new(period: size = 21, multiplier: float = 2.0);
        StochasticOscillator::new(fast_k_period: size = 5, slow_k_period: size = 3, slow_k_average_type: average = 0, slow_d_period: size = 3, slow_d_average_type: average = 0);
        StochasticRelativeStrengthIndex::new(time_period: size = 14, fast_k_period: size = 5, fast_d_period: size = 3, fast_d_average_type: average = 0);
        SuperSmoother::new(period: size = 10);
        Supertrend::new(timeperiod: size = 7, multiplier: float_or_infinity = 3.0);
        SwingHighLow::new(swing_length: size = 5);
        TimeOfDayReturnProfile::new(buckets: size = 24, utc_offset_minutes: minutes = 0);
        TimeSegmentedVolume::new(period: size = 18);
        TimeSeriesRank::new(timeperiod: size = 14);
        TradeVolumeIndex::new(min_tick: float = 0.25);
        TriangularMovingAverage::new(timeperiod: size = 30);
        TripleExponentialAverage::new(timeperiod: size = 5, volume_factor: float = 0.7);
        TripleExponentialMovingAverage::new(timeperiod: size = 30);
        TripleExponentialRateOfChange::new(timeperiod: size = 30);
        TrueStrengthIndex::new(fast: size = 13, slow: size = 25);
        TwiggsMoneyFlow::new(period: size = 21);
        UlcerIndex::new(timeperiod: size = 14);
        UltimateOscillator::new(timeperiod1: size = 7, timeperiod2: size = 14, timeperiod3: size = 28);
        VariableIndexDynamicAverage::new(length: size = 14, cmo_period: size = 9, alpha: float = 0.2);
        VariablePeriodMovingAverage::new(min_period: size = 2, max_period: size = 30, average_type: average = 0);
        VolumeByTimeProfile::new(buckets: size = 24, utc_offset_minutes: minutes = 0);
        VolumeOscillator::new(fast: size = 5, slow: size = 10);
        VolumeRelativeStrengthIndex::new(period: size = 14);
        VolumeWeightedMovingAverage::new(timeperiod: size = 10);
        VolumeWeightedMovingAverageConvergenceDivergence::new(fast: size = 12, slow: size = 26, signal: size = 9);
        VolumeZoneOscillator::new(timeperiod: size = 14);
        Vortex::new(window: size = 14);
        WeightedMovingAverage::new(timeperiod: size = 30);
        WilliamsPercentR::new(timeperiod: size = 14);
        YangZhang::new(timeperiod: size = 20);
        ZeroLagExponentialMovingAverage::new(timeperiod: size = 10);
        ZigZag::new(threshold: float = 0.05);
    }
}
