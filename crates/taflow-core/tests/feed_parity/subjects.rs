//! The classes behind one interface, so that each rule is written once.

use taflow::indicators::*;
use taflow::ma_type::MaType;
use taflow::stream::StreamingIndicator;

/// The outputs of one bar; a class with fewer than three leaves the others at 0.
pub type Row = [f64; 3];
/// One bar, or the series of one: open, high, low and close of a candle, of which
/// `BollingerBands` takes the high, high, low, close and volume of
/// `KlingerVolumeOscillator`, high, low and close of an extremum, else one or two
/// returns.
pub type Bar = [f64; 4];
pub type Series<'a> = [&'a [f64]; 4];

/// One state.
pub trait Subject {
    /// Appends one bar. Returns what `append` returns, and what the history holds.
    fn tick(&mut self, bar: Bar) -> (Option<Row>, Row);
    /// Feeds a slice. Returns what the history holds.
    fn feed(&mut self, bars: Series) -> Vec<Row>;
    fn latest(&self) -> Option<Row>;
    fn restart(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bands,
    Candle,
    Extremum,
    Returns,
    Volume,
}

/// How a class is made from three small numbers of at least 2.
type Make = fn([usize; 3]) -> Box<dyn Subject>;

#[derive(Clone, Copy)]
pub struct Class {
    pub name: &'static str,
    pub kind: Kind,
    /// What the history holds where the class has no result.
    pub silent: Row,
    pub make: Make,
}

const NAN: f64 = f64::NAN;

/// A class whose history is made of what `append` returns.
macro_rules! subject {
    ($class:ident, $silent:expr, |$state:ident, $a:ident, $b:ident, $c:ident, $d:ident| $append:expr,
     |$out:ident| $extend:expr) => {
        impl Subject for $class {
            fn tick(&mut self, [$a, $b, $c, $d]: Bar) -> (Option<Row>, Row) {
                let $state = self;
                let value = $append.map(|value| [f64::from(value), 0.0, 0.0]);
                (value, value.unwrap_or($silent))
            }
            fn feed(&mut self, [$a, $b, $c, $d]: Series) -> Vec<Row> {
                let $state = self;
                let mut $out = Vec::new();
                $extend;
                $out.iter()
                    .map(|&value| [f64::from(value), 0.0, 0.0])
                    .collect()
            }
            fn latest(&self) -> Option<Row> {
                self.value().map(|value| [f64::from(value), 0.0, 0.0])
            }
            fn restart(&mut self) {
                self.reset();
            }
        }
    };
}

macro_rules! candles {
    ($($class:ident)*) => {
        $(subject!($class, [0.0; 3], |s, o, h, l, c| s.append(o, h, l, c),
            |out| s.extend_slices_into(o, h, l, c, &mut out).unwrap());)*
        const CANDLES: &[Class] = &[$(Class {
            name: stringify!($class),
            kind: Kind::Candle,
            silent: [0.0; 3],
            make: |_| Box::new($class::new()),
        }),*];
    };
}

macro_rules! returns {
    ($($class:ident($($more:expr),*))*) => {
        $(subject!($class, [NAN, 0.0, 0.0], |s, a, _b, _c, _d| s.append(a),
            |out| s.extend_slice_into(a, &mut out));)*
        const RETURNS: &[Class] = &[$(Class {
            name: stringify!($class),
            kind: Kind::Returns,
            silent: [NAN, 0.0, 0.0],
            make: |[period, ..]| Box::new($class::new(period $(, $more)*).unwrap()),
        }),*];
    };
}

candles! {
    CandleAbandonedBaby CandleAdvanceBlock CandleBeltHold CandleBreakaway
    CandleClosingMarubozu CandleConcealBabySwall CandleCounterAttack
    CandleDarkCloudCover CandleDoji CandleDojiStar CandleDragonflyDoji
    CandleEngulfing CandleEveningDojiStar CandleEveningStar
    CandleGapSideSideWhite CandleGravestoneDoji CandleHammer CandleHangingMan
    CandleHarami CandleHaramiCross CandleHighWave CandleHikkake
    CandleHikkakeModified CandleHomingPigeon CandleIdenticalThreeCrows
    CandleInNeck CandleInvertedHammer CandleKicking CandleKickingByLength
    CandleLadderBottom CandleLongLeggedDoji CandleLongLine CandleMarubozu
    CandleMatchingLow CandleMatHold CandleMorningDojiStar CandleMorningStar
    CandleOnNeck CandlePiercing CandleRickshawman CandleRiseFallThreeMethods
    CandleSeparatingLines CandleShootingStar CandleShortLine CandleSpinningTop
    CandleStalledPattern CandleStickSandwich CandleTakuri CandleTasukiGap
    CandleThreeBlackCrows CandleThreeInside CandleThreeLineStrike
    CandleThreeOutside CandleThreeStarsInSouth CandleThreeWhiteSoldiers
    CandleThrusting CandleTriStar CandleTwoCrows CandleUniqueThreeRiver
    CandleUpDownSideGapThreeMethods CandleUpsideGapTwoCrows
}

returns! {
    RollingConditionalValueAtRisk(0.8)
    RollingKellyCriterion()
    RollingLinearRegression()
    RollingLinearRegressionAngle()
    RollingLinearRegressionIntercept()
    RollingLinearRegressionSlope()
    RollingOmegaRatio(0.0)
    RollingProfitFactor()
    RollingTimeSeriesForecast()
    RollingValueAtRisk(0.8)
}

subject!(
    MovingAverage,
    [NAN, 0.0, 0.0],
    |s, a, _b, _c, _d| s.append(a),
    |out| s.extend_slice_into(a, &mut out)
);

// It has no bulk path: the extension module appends bar by bar too.
subject!(
    RollingTreynorRatio,
    [NAN, 0.0, 0.0],
    |s, a, b, _c, _d| s.append(a, b),
    |out| out.extend(
        a.iter()
            .zip(b)
            .map(|(&a, &b)| s.append(a, b).unwrap_or(NAN))
    )
);

impl Subject for KlingerVolumeOscillator {
    fn tick(&mut self, [high, low, close, volume]: Bar) -> (Option<Row>, Row) {
        let value = self.append(high, low, close, volume);
        let (oscillator, signal) = self.outputs();
        (
            value.map(|v| [v.oscillator, v.signal, 0.0]),
            [oscillator, signal, 0.0],
        )
    }
    fn feed(&mut self, [high, low, close, volume]: Series) -> Vec<Row> {
        let (mut oscillator, mut signal) = (Vec::new(), Vec::new());
        self.extend_slice_into(high, low, close, volume, &mut oscillator, &mut signal)
            .unwrap();
        oscillator
            .into_iter()
            .zip(signal)
            .map(|(oscillator, signal)| [oscillator, signal, 0.0])
            .collect()
    }
    fn latest(&self) -> Option<Row> {
        self.value().map(|v| [v.oscillator, v.signal, 0.0])
    }
    fn restart(&mut self) {
        self.reset();
    }
}

impl Subject for BollingerBands {
    fn tick(&mut self, [_, price, ..]: Bar) -> (Option<Row>, Row) {
        let value = self.append(price).map(|v| [v.upper, v.middle, v.lower]);
        (value, value.unwrap_or([NAN; 3]))
    }
    fn feed(&mut self, [_, price, ..]: Series) -> Vec<Row> {
        let (mut upper, mut middle, mut lower) = (Vec::new(), Vec::new(), Vec::new());
        self.extend_slices_into(price, &mut upper, &mut middle, &mut lower);
        assert_eq!([upper.len(), middle.len()], [lower.len(); 2]);
        (0..lower.len())
            .map(|bar| [upper[bar], middle[bar], lower[bar]])
            .collect()
    }
    fn latest(&self) -> Option<Row> {
        self.value().map(|v| [v.upper, v.middle, v.lower])
    }
    fn restart(&mut self) {
        self.reset();
    }
}

/// `BollingerBands` once for each average, so that each has its own cases.
macro_rules! bands {
    ($($average:ident)*) => {
        const BANDS: &[Class] = &[$(Class {
            name: concat!("BollingerBands of ", stringify!($average)),
            kind: Kind::Bands,
            silent: [NAN; 3],
            make: |[period, ..]| {
                Box::new(BollingerBands::new(period, 2.0, 1.5, MaType::$average).unwrap())
            },
        }),*];
    };
}

bands! {
    SimpleMovingAverage ExponentialMovingAverage WeightedMovingAverage
    DoubleExponentialMovingAverage TripleExponentialMovingAverage
    TriangularMovingAverage KaufmanAdaptiveMovingAverage
    MesaAdaptiveMovingAverage TripleExponentialAverage
}

/// The two outputs of an extremum as a row.
pub fn row([first, second]: [f64; 2]) -> Row {
    [first, second, 0.0]
}

/// A class around a rolling maximum, a rolling minimum or both. An output that
/// is made of the two others is left out.
macro_rules! extremum {
    ($class:ident, |$state:ident, $high:ident, $low:ident, $close:ident| $append:expr,
     |$value:ident| $row:expr, |$first:ident, $second:ident| $extend:expr) => {
        impl Subject for $class {
            fn tick(&mut self, [$high, $low, $close, _]: Bar) -> (Option<Row>, Row) {
                let $state = self;
                let value = $append.map(|$value| row($row));
                (value, value.unwrap_or(row([NAN; 2])))
            }
            fn feed(&mut self, [$high, $low, $close, _]: Series) -> Vec<Row> {
                let $state = self;
                let (mut $first, mut $second) = (Vec::new(), Vec::new());
                $extend;
                if $second.is_empty() {
                    $second.clone_from(&$first);
                }
                $first
                    .into_iter()
                    .zip($second)
                    .map(|(a, b)| row([a, b]))
                    .collect()
            }
            fn latest(&self) -> Option<Row> {
                self.value().map(|$value| row($row))
            }
            fn restart(&mut self) {
                self.reset();
            }
        }
    };
}

extremum!(
    RollingMaximum,
    |s, high, _low, _close| s.append(high),
    |v| [v; 2],
    |out, same| s.extend_slice_into(high, &mut out)
);
extremum!(
    RollingMinimum,
    |s, _high, low, _close| s.append(low),
    |v| [v; 2],
    |out, same| s.extend_slice_into(low, &mut out)
);
extremum!(
    RollingMinMax,
    |s, high, _low, _close| s.append(high),
    |v| [v.minimum, v.maximum],
    |min, max| s.extend_slices_into(high, &mut min, &mut max)
);
extremum!(
    RollingMidpoint,
    |s, high, _low, _close| s.append(high),
    |v| [v; 2],
    |out, same| s.extend_slice_into(high, &mut out)
);
extremum!(
    RollingMidprice,
    |s, high, low, _close| s.append(high, low),
    |v| [v; 2],
    |out, same| s.extend_slices_into(high, low, &mut out).unwrap()
);
extremum!(
    Donchian,
    |s, high, low, _close| s.append(high, low),
    |v| [v.upper, v.lower],
    |upper, lower| s
        .extend_slices_into(high, low, &mut upper, &mut lower, &mut Vec::new())
        .unwrap()
);
extremum!(
    WilliamsPercentR,
    |s, high, low, close| s.append(high, low, close),
    |v| [v; 2],
    |out, same| s.extend_slices_into(high, low, close, &mut out).unwrap()
);
extremum!(
    FastStochasticOscillator,
    |s, high, low, close| s.append(high, low, close),
    |v| [v.fastk, v.fastd],
    |k, d| s
        .extend_slices_into(high, low, close, &mut k, &mut d)
        .unwrap()
);
extremum!(
    StochasticOscillator,
    |s, high, low, close| s.append(high, low, close),
    |v| [v.slowk, v.slowd],
    |k, d| s
        .extend_slices_into(high, low, close, &mut k, &mut d)
        .unwrap()
);

/// Every class that takes a rolling extremum in bulk, but for the one that takes
/// it of an RSI, which is never -0.0. Those that take a period of 1 get it too.
pub fn extrema() -> Vec<Class> {
    macro_rules! class {
        ($class:ident, $make:expr) => {
            Class {
                name: stringify!($class),
                kind: Kind::Extremum,
                silent: [NAN, NAN, 0.0],
                make: $make,
            }
        };
    }
    macro_rules! with_a_period {
        ($($class:ident)*) => {
            vec![$(class!($class, |[more, ..]| Box::new($class::new(more - 1).unwrap()))),*]
        };
    }
    let mut classes = with_a_period! {
        RollingMaximum RollingMinimum RollingMinMax RollingMidpoint RollingMidprice
        Donchian
    };
    classes.push(class!(WilliamsPercentR, |[period, ..]| {
        Box::new(WilliamsPercentR::new(period).unwrap())
    }));
    classes.push(class!(FastStochasticOscillator, |[more, average, _]| {
        Box::new(
            FastStochasticOscillator::new(more - 1, average - 1, MaType::SimpleMovingAverage)
                .unwrap(),
        )
    }));
    classes.push(class!(StochasticOscillator, |[more, slow, average]| {
        let (slow, average) = (slow - 1, average - 1);
        Box::new(
            StochasticOscillator::new(
                more - 1,
                slow,
                MaType::SimpleMovingAverage,
                average,
                MaType::SimpleMovingAverage,
            )
            .unwrap(),
        )
    }));
    classes
}

/// Every class of the rules that hold for all data.
pub fn classes() -> Vec<Class> {
    let treynor = Class {
        name: "RollingTreynorRatio",
        kind: Kind::Returns,
        silent: [NAN, 0.0, 0.0],
        make: |[period, ..]| Box::new(RollingTreynorRatio::new(period).unwrap()),
    };
    let average = Class {
        name: "MovingAverage",
        kind: Kind::Returns,
        silent: [NAN, 0.0, 0.0],
        make: |[period, left, right]| {
            let average_type = MaType::try_from(((left + right) % 9) as i32).unwrap();
            Box::new(MovingAverage::new(period, average_type).unwrap())
        },
    };
    let klinger = Class {
        name: "KlingerVolumeOscillator",
        kind: Kind::Volume,
        silent: [NAN, NAN, 0.0],
        make: |[fast, more, signal]| {
            Box::new(KlingerVolumeOscillator::new(fast, fast + more, signal).unwrap())
        },
    };
    [CANDLES, RETURNS, BANDS, &[treynor, average, klinger]].concat()
}
