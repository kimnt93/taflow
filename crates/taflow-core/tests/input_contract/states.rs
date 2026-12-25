//! Every state that takes several series in one call.
//!
//! `source.rs` compares this table with the source, so a new state cannot be left out.

use taflow::indicators::*;
use taflow::{MaType, TaResult};

/// A state with its output vectors, behind one interface.
pub trait Bulk {
    fn extend(&mut self, series: &[&[f64]]) -> TaResult<()>;
    /// Appends one bar and returns the text of the answer.
    fn append(&mut self, bar: &[f64]) -> String;
    /// The text of the latest value and of the output vectors.
    ///
    /// The text of a float gives its bits back, except those that tell one NaN
    /// from another.
    fn seen(&self) -> String;
    /// Whether the state has a value.
    fn warm(&self) -> bool;
}

pub struct Method {
    /// The class and the method, such as `Aroon::extend_slices_into`.
    pub name: &'static str,
    pub inputs: &'static [&'static str],
    pub make: fn() -> Box<dyn Bulk>,
}

/// A value of an input: a price, or the flag of an anchor.
trait Value: Copy {
    fn from_number(number: f64) -> Self;
}

impl Value for f64 {
    fn from_number(number: f64) -> Self {
        number
    }
}

impl Value for bool {
    fn from_number(number: f64) -> Self {
        number > 0.0
    }
}

fn values<T: Value>(numbers: &[f64]) -> Vec<T> {
    numbers.iter().copied().map(T::from_number).collect()
}

macro_rules! methods {
    ($($class:ident :: $method:ident($($input:ident),*) -> ($($output:ident: $kind:ty),*)
        = $state:expr;)*) => {
        vec![$({
            struct Held {
                state: $class,
                $($output: $kind,)*
            }

            impl Bulk for Held {
                fn extend(&mut self, series: &[&[f64]]) -> TaResult<()> {
                    let [$($input),*] = series else { panic!("the number of inputs") };
                    self.state
                        .$method($(&values($input),)* $(&mut self.$output),*)
                        .map(|_| ())
                }

                fn append(&mut self, bar: &[f64]) -> String {
                    let &[$($input),*] = bar else { panic!("the number of inputs") };
                    format!("{:?}", self.state.append($(Value::from_number($input)),*))
                }

                fn seen(&self) -> String {
                    format!("{:?} {:?}", self.state.value(), ($(&self.$output,)*))
                }

                fn warm(&self) -> bool {
                    self.state.value().is_some()
                }
            }

            Method {
                name: concat!(stringify!($class), "::", stringify!($method)),
                inputs: &[$(stringify!($input)),*],
                make: || Box::new(Held { state: $state, $($output: Default::default(),)* }),
            }
        }),*]
    };
}

macro_rules! candles {
    ($($class:ident)*) => {
        methods! {$(
            $class::extend_slices_into(open, high, low, close) -> (output: Vec<i32>)
                = $class::new();
        )*}
    };
}

pub fn methods() -> Vec<Method> {
    let mut methods = candles! {
        CandleAbandonedBaby
        CandleAdvanceBlock
        CandleBeltHold
        CandleBreakaway
        CandleClosingMarubozu
        CandleConcealBabySwall
        CandleCounterAttack
        CandleDarkCloudCover
        CandleDoji
        CandleDojiStar
        CandleDragonflyDoji
        CandleEngulfing
        CandleEveningDojiStar
        CandleEveningStar
        CandleGapSideSideWhite
        CandleGravestoneDoji
        CandleHammer
        CandleHangingMan
        CandleHarami
        CandleHaramiCross
        CandleHighWave
        CandleHikkake
        CandleHikkakeModified
        CandleHomingPigeon
        CandleIdenticalThreeCrows
        CandleInNeck
        CandleInvertedHammer
        CandleKicking
        CandleKickingByLength
        CandleLadderBottom
        CandleLongLeggedDoji
        CandleLongLine
        CandleMarubozu
        CandleMatHold
        CandleMatchingLow
        CandleMorningDojiStar
        CandleMorningStar
        CandleOnNeck
        CandlePiercing
        CandleRickshawman
        CandleRiseFallThreeMethods
        CandleSeparatingLines
        CandleShootingStar
        CandleShortLine
        CandleSpinningTop
        CandleStalledPattern
        CandleStickSandwich
        CandleTakuri
        CandleTasukiGap
        CandleThreeBlackCrows
        CandleThreeInside
        CandleThreeLineStrike
        CandleThreeOutside
        CandleThreeStarsInSouth
        CandleThreeWhiteSoldiers
        CandleThrusting
        CandleTriStar
        CandleTwoCrows
        CandleUniqueThreeRiver
        CandleUpDownSideGapThreeMethods
        CandleUpsideGapTwoCrows
    };
    methods.extend(others());
    methods
}

fn others() -> Vec<Method> {
    methods! {
        AccelerationBands::extend_slices_into(high, low, close) -> (upper_out: Vec<f64>, middle_out: Vec<f64>, lower_out: Vec<f64>)
            = AccelerationBands::new(5).unwrap();
        AccumulationDistribution::extend_slices_into(high, low, close, volume) -> (output: Vec<f64>)
            = AccumulationDistribution::new().unwrap();
        AccumulationDistributionOscillator::extend_slices_into(high, low, close, volume) -> (output: Vec<f64>)
            = AccumulationDistributionOscillator::new(3, 6).unwrap();
        AnchoredVolumeWeightedAveragePrice::extend_slices_into(high, low, close, volume, anchor) -> (average_output: Vec<f64>, upper_output: Vec<f64>, lower_output: Vec<f64>)
            = AnchoredVolumeWeightedAveragePrice::new(1.0).unwrap();
        Aroon::extend_slices_into(high, low) -> (down_output: Vec<f64>, up_output: Vec<f64>)
            = Aroon::new(5).unwrap();
        AroonOscillator::extend_slices_into(high, low) -> (output: Vec<f64>)
            = AroonOscillator::new(5).unwrap();
        AverageDirectionalIndex::try_extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = AverageDirectionalIndex::new(5).unwrap();
        AverageDirectionalIndexRating::try_extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = AverageDirectionalIndexRating::new(5).unwrap();
        AveragePrice::extend_slices_into(open, high, low, close) -> (output: Vec<f64>)
            = AveragePrice::new().unwrap();
        AverageTrueRange::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = AverageTrueRange::new(5).unwrap();
        BalanceOfPower::extend_slices_into(open, high, low, close) -> (output: Vec<f64>)
            = BalanceOfPower::new().unwrap();
        CommodityChannelIndex::extend_slice(high, low, close) -> ()
            = CommodityChannelIndex::new(5).unwrap();
        Cross::extend_slices_into(left, right) -> (output: Vec<f64>)
            = Cross::new();
        Crossover::extend_slices_into(left, right) -> (output: Vec<f64>)
            = Crossover::new();
        Crossunder::extend_slices_into(left, right) -> (output: Vec<f64>)
            = Crossunder::new();
        DirectionalMovementIndex::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = DirectionalMovementIndex::new(5).unwrap();
        Donchian::extend_slices_into(high, low) -> (upper_out: Vec<f64>, lower_out: Vec<f64>, middle_out: Vec<f64>)
            = Donchian::new(5).unwrap();
        FastStochasticOscillator::extend_slices_into(high, low, close) -> (fastk_out: Vec<f64>, fastd_out: Vec<f64>)
            = FastStochasticOscillator::new(5, 3, MaType::SimpleMovingAverage).unwrap();
        HeikinAshi::extend_slices_into(open, high, low, close) -> (open_output: Vec<f64>, high_output: Vec<f64>, low_output: Vec<f64>, close_output: Vec<f64>)
            = HeikinAshi::new().unwrap();
        HigherHigh::extend_slices_into(high, low) -> (output: Vec<f64>)
            = HigherHigh::new();
        InsideBar::extend_slices_into(high, low) -> (output: Vec<f64>)
            = InsideBar::new();
        IntradayMomentumIndex::extend_slice_into(open, close) -> (output: Vec<f64>)
            = IntradayMomentumIndex::new(5).unwrap();
        KlingerVolumeOscillator::extend_slice_into(high, low, close, volume) -> (oscillator: Vec<f64>, signal: Vec<f64>)
            = KlingerVolumeOscillator::new(3, 6, 3).unwrap();
        LowerLow::extend_slices_into(high, low) -> (output: Vec<f64>)
            = LowerLow::new();
        MathAdd::extend_slices_into(left, right) -> (output: Vec<f64>)
            = MathAdd::new().unwrap();
        MathDivide::extend_slices_into(left, right) -> (output: Vec<f64>)
            = MathDivide::new().unwrap();
        MathMultiply::extend_slices_into(left, right) -> (output: Vec<f64>)
            = MathMultiply::new().unwrap();
        MathSubtract::extend_slices_into(left, right) -> (output: Vec<f64>)
            = MathSubtract::new().unwrap();
        MedianPrice::extend_slices_into(high, low) -> (output: Vec<f64>)
            = MedianPrice::new().unwrap();
        MinusDirectionalIndicator::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = MinusDirectionalIndicator::new(5).unwrap();
        MoneyFlowIndex::extend_slices_into(high, low, close, volume) -> (output: Vec<f64>)
            = MoneyFlowIndex::new(5).unwrap();
        MoneyFlowIndex::extend_slice(high, low, close, volume) -> ()
            = MoneyFlowIndex::new(5).unwrap();
        NormalizedAverageTrueRange::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = NormalizedAverageTrueRange::new(5).unwrap();
        OnBalanceVolume::extend_slices_into(close, volume) -> (output: Vec<f64>)
            = OnBalanceVolume::new().unwrap();
        OpeningRange::extend_slice_into(high, low, close, anchor) -> (output_high: Vec<f64>, output_low: Vec<f64>, breakout: Vec<i32>)
            = OpeningRange::try_new(5).unwrap();
        OutsideBar::extend_slices_into(high, low) -> (output: Vec<f64>)
            = OutsideBar::new();
        ParabolicMovingAverageStop::extend_slice_into(high, low, close) -> (stops: Vec<f64>, trends: Vec<i32>)
            = ParabolicMovingAverageStop::new(5, 3.0).unwrap();
        ParabolicSar::try_extend_slice_into(high, low) -> (output: Vec<f64>)
            = ParabolicSar::try_new(0.02, 0.2).unwrap();
        ParabolicSarExtended::try_extend_slice_into(high, low) -> (output: Vec<f64>)
            = ParabolicSarExtended::try_new(0.0, 0.0, 0.02, 0.02, 0.2, 0.02, 0.02, 0.2).unwrap();
        PivotPoints::extend_slice_into(high, low, close, anchor) -> (output: [Vec<f64>; 5])
            = PivotPoints::new();
        PlusDirectionalIndicator::try_extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = PlusDirectionalIndicator::new(5).unwrap();
        RollingBeta::extend_slices_into(input0, input1) -> (output: Vec<f64>)
            = RollingBeta::new(5).unwrap();
        RollingCorrelation::extend_slices_into(input0, input1) -> (output: Vec<f64>)
            = RollingCorrelation::new(5).unwrap();
        RollingKendallRankCorrelation::extend_slices_into(x, y) -> (output: Vec<f64>)
            = RollingKendallRankCorrelation::new(5).unwrap();
        RollingMidprice::extend_slices_into(high, low) -> (output: Vec<f64>)
            = RollingMidprice::new(5).unwrap();
        SessionVolumeLevels::extend_slice_into(high, low, close, volume, anchor) -> (point_of_control: Vec<f64>, value_area_high: Vec<f64>, value_area_low: Vec<f64>)
            = SessionVolumeLevels::new(24, 0.7).unwrap();
        SmoothedTrendChannel::extend_slice_into(high, low, close) -> (lower: Vec<f64>, upper: Vec<f64>)
            = SmoothedTrendChannel::new(5).unwrap();
        StochasticOscillator::extend_slices_into(high, low, close) -> (slowk_out: Vec<f64>, slowd_out: Vec<f64>)
            = StochasticOscillator::new(5, 3, MaType::SimpleMovingAverage, 3, MaType::SimpleMovingAverage).unwrap();
        TrueRange::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = TrueRange::new().unwrap();
        TypicalPrice::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = TypicalPrice::new().unwrap();
        UltimateOscillator::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = UltimateOscillator::new(5, 6, 9).unwrap();
        VariablePeriodMovingAverage::extend_slices_into(input, periods) -> (output: Vec<f64>)
            = VariablePeriodMovingAverage::new(2, 6, MaType::SimpleMovingAverage).unwrap();
        WeightedClose::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = WeightedClose::new().unwrap();
        WilliamsPercentR::extend_slices_into(high, low, close) -> (output: Vec<f64>)
            = WilliamsPercentR::new(5).unwrap();
    }
}
