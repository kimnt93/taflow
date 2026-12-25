//! The 15 classes behind one interface, so that each rule is written once.

use taflow::indicators::*;
use taflow::ma_type::MaType;
use taflow::stream::StreamingIndicator;

/// The outputs of one bar; places that a class does not have stay 0.
pub type Row = [f64; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    RollingMaximum,
    RollingMinimum,
    RollingMinMax,
    RollingMidpoint,
    RollingMidprice,
    RollingMaximumIndex,
    RollingMinimumIndex,
    RollingMinMaxIndex,
    Donchian,
    WilliamsPercentR,
    Aroon,
    AroonOscillator,
    FastStochasticOscillator,
    StochasticOscillator,
    StochasticRelativeStrengthIndex,
}

use Class as C;

pub const CLASSES: [Class; 15] = [
    C::RollingMaximum,
    C::RollingMinimum,
    C::RollingMinMax,
    C::RollingMidpoint,
    C::RollingMidprice,
    C::RollingMaximumIndex,
    C::RollingMinimumIndex,
    C::RollingMinMaxIndex,
    C::Donchian,
    C::WilliamsPercentR,
    C::Aroon,
    C::AroonOscillator,
    C::FastStochasticOscillator,
    C::StochasticOscillator,
    C::StochasticRelativeStrengthIndex,
];

impl Class {
    pub fn least_period(self) -> usize {
        match self {
            C::Aroon | C::AroonOscillator | C::WilliamsPercentR => 2,
            _ => 1,
        }
    }

    pub fn averages(self) -> usize {
        match self {
            C::StochasticOscillator => 2,
            C::FastStochasticOscillator | C::StochasticRelativeStrengthIndex => 1,
            _ => 0,
        }
    }
}

/// One moving average: its number of `MaType`, and its period.
pub type Average = (i32, usize);

/// The parameters of a class; `averages` and `rsi` only where it has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parameters {
    pub period: usize,
    pub averages: [Average; 2],
    pub rsi: usize,
}

/// One state; a bar is high, low and close, and a class of one series takes close.
pub trait Subject {
    fn tick(&mut self, bar: [f64; 3]) -> Option<Row>;
    fn feed(&mut self, bars: [&[f64]; 3]) -> Vec<Row>;
    fn latest(&self) -> Option<Row>;
    fn restart(&mut self);
}

fn rows(columns: &[Vec<f64>]) -> Vec<Row> {
    (0..columns[0].len())
        .map(|bar| {
            let mut row = [0.0; 3];
            for (place, column) in row.iter_mut().zip(columns) {
                *place = column[bar];
            }
            row
        })
        .collect()
}

/// The public value of the index pair has no NaN; `usize::MAX` says "no index".
fn index(value: usize) -> f64 {
    if value == usize::MAX {
        f64::NAN
    } else {
        value as f64
    }
}

macro_rules! subject {
    ($class:ty, |$state:ident, $h:ident, $l:ident, $c:ident| $append:expr,
     |$out:ident| $extend:expr, |$value:ident| $row:expr) => {
        impl Subject for $class {
            fn tick(&mut self, [$h, $l, $c]: [f64; 3]) -> Option<Row> {
                let $state = self;
                $append.map(|$value| $row)
            }
            fn feed(&mut self, [$h, $l, $c]: [&[f64]; 3]) -> Vec<Row> {
                let $state = self;
                #[allow(unused_mut, reason = "each class fills as many as it has outputs")]
                let mut $out = [Vec::new(), Vec::new(), Vec::new()];
                $extend;
                let filled = $out.iter().take_while(|column| !column.is_empty()).count();
                if filled == 0 {
                    return Vec::new();
                }
                rows(&$out[..filled])
            }
            fn latest(&self) -> Option<Row> {
                self.value().map(|$value| $row)
            }
            fn restart(&mut self) {
                self.reset();
            }
        }
    };
}

macro_rules! single {
    ($($class:ident),*) => {$(
        subject!($class, |s, _h, _l, c| s.append(c),
            |out| s.extend_slice_into(c, &mut out[0]), |v| [v, 0.0, 0.0]);
    )*};
}

single!(
    RollingMaximum,
    RollingMinimum,
    RollingMidpoint,
    RollingMaximumIndex,
    RollingMinimumIndex
);
subject!(
    RollingMinMax,
    |s, _h, _l, c| s.append(c),
    |out| {
        let [minimum, maximum, _] = &mut out;
        s.extend_slices_into(c, minimum, maximum)
    },
    |v| [v.minimum, v.maximum, 0.0]
);
subject!(
    RollingMinMaxIndex,
    |s, _h, _l, c| Some(s.append(c)),
    |out| {
        let [minimum, maximum, _] = &mut out;
        s.extend_slices_into(c, minimum, maximum)
    },
    |v| [index(v.minimum), index(v.maximum), 0.0]
);
subject!(
    RollingMidprice,
    |s, h, l, _c| s.append(h, l),
    |out| s.extend_slices_into(h, l, &mut out[0]).unwrap(),
    |v| [v, 0.0, 0.0]
);
subject!(
    Donchian,
    |s, h, l, _c| s.append(h, l),
    |out| {
        let [upper, lower, middle] = &mut out;
        s.extend_slices_into(h, l, upper, lower, middle).unwrap()
    },
    |v| [v.upper, v.lower, v.middle]
);
subject!(
    WilliamsPercentR,
    |s, h, l, c| s.append(h, l, c),
    |out| s.extend_slices_into(h, l, c, &mut out[0]).unwrap(),
    |v| [v, 0.0, 0.0]
);
subject!(
    Aroon,
    |s, h, l, _c| s.append(h, l),
    |out| {
        let [down, up, _] = &mut out;
        s.extend_slices_into(h, l, down, up).unwrap()
    },
    |v| [v.down, v.up, 0.0]
);
subject!(
    AroonOscillator,
    |s, h, l, _c| s.append(h, l),
    |out| s.extend_slices_into(h, l, &mut out[0]).unwrap(),
    |v| [v, 0.0, 0.0]
);
subject!(
    FastStochasticOscillator,
    |s, h, l, c| s.append(h, l, c),
    |out| {
        let [fastk, fastd, _] = &mut out;
        s.extend_slices_into(h, l, c, fastk, fastd).unwrap()
    },
    |v| [v.fastk, v.fastd, 0.0]
);
subject!(
    StochasticOscillator,
    |s, h, l, c| s.append(h, l, c),
    |out| {
        let [slowk, slowd, _] = &mut out;
        s.extend_slices_into(h, l, c, slowk, slowd).unwrap()
    },
    |v| [v.slowk, v.slowd, 0.0]
);
subject!(
    StochasticRelativeStrengthIndex,
    |s, _h, _l, c| s.append(c),
    |out| {
        let [fastk, fastd, _] = &mut out;
        s.extend_slices_into(c, fastk, fastd)
    },
    |v| [v.fastk, v.fastd, 0.0]
);

pub fn average_type(number: i32) -> MaType {
    MaType::try_from(number).unwrap()
}

/// A new, empty state of a class.
pub fn make(class: Class, parameters: &Parameters) -> Box<dyn Subject> {
    let period = parameters.period;
    let [(k, k_period), (d, d_period)] = parameters.averages;
    let (k, d) = (average_type(k), average_type(d));
    match class {
        C::RollingMaximum => Box::new(RollingMaximum::new(period).unwrap()),
        C::RollingMinimum => Box::new(RollingMinimum::new(period).unwrap()),
        C::RollingMinMax => Box::new(RollingMinMax::new(period).unwrap()),
        C::RollingMidpoint => Box::new(RollingMidpoint::new(period).unwrap()),
        C::RollingMidprice => Box::new(RollingMidprice::new(period).unwrap()),
        C::RollingMaximumIndex => Box::new(RollingMaximumIndex::new(period).unwrap()),
        C::RollingMinimumIndex => Box::new(RollingMinimumIndex::new(period).unwrap()),
        C::RollingMinMaxIndex => Box::new(RollingMinMaxIndex::new(period).unwrap()),
        C::Donchian => Box::new(Donchian::new(period).unwrap()),
        C::WilliamsPercentR => Box::new(WilliamsPercentR::new(period).unwrap()),
        C::Aroon => Box::new(Aroon::new(period).unwrap()),
        C::AroonOscillator => Box::new(AroonOscillator::new(period).unwrap()),
        C::FastStochasticOscillator => {
            Box::new(FastStochasticOscillator::new(period, k_period, k).unwrap())
        }
        C::StochasticOscillator => {
            Box::new(StochasticOscillator::new(period, k_period, k, d_period, d).unwrap())
        }
        C::StochasticRelativeStrengthIndex => Box::new(
            StochasticRelativeStrengthIndex::new(parameters.rsi, period, k_period, k).unwrap(),
        ),
    }
}
