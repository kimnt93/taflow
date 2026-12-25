//! What the rules ask of each class, bar by bar, with a fresh look at every window.
//!
//! Nothing here comes from the kernels. The averages and the RSI around the
//! extrema are the public classes, fed one value at a time.

use std::cmp::Ordering;

use taflow::indicators::*;
use taflow::stream::StreamingIndicator;

use super::subjects::{average_type, Average, Class, Parameters, Row};

#[derive(Clone, Copy)]
enum Side {
    Highest,
    Lowest,
}

/// The last `width` bars up to `bar`, or `None` while there are fewer.
fn window(series: &[f64], width: usize, bar: usize) -> Option<&[f64]> {
    (bar + 1 >= width).then(|| &series[bar + 1 - width..=bar])
}

fn holds_nan(values: &[f64]) -> bool {
    values.iter().any(|value| value.is_nan())
}

/// Places of the window that hold its extremum, oldest first. No NaN is in it.
fn places(window: &[f64], side: Side) -> Vec<usize> {
    let order = |a: &f64, b: &f64| a.partial_cmp(b).unwrap_or(Ordering::Equal);
    let best = match side {
        Side::Highest => window.iter().copied().max_by(order),
        Side::Lowest => window.iter().copied().min_by(order),
    };
    (0..window.len())
        .filter(|&place| Some(window[place]) == best)
        .collect()
}

/// The extremum of the window that ends at `bar`: NaN if the window holds one.
///
/// The first `bulk` bars were made from a whole slice, the others one by one.
/// It matters only for 0.0 and -0.0, which are equal: which one is the answer.
fn extremum(series: &[f64], width: usize, bar: usize, side: Side, bulk: usize) -> Option<f64> {
    let window = window(series, width, bar)?;
    if holds_nan(window) {
        return Some(f64::NAN);
    }
    let places = places(window, side);
    if bar >= bulk {
        return Some(window[places[places.len() - 1]]);
    }
    // The slice is cut into blocks of one period, from the start of the stretch
    // without a NaN. The part of the window in the older block wins a tie with
    // its newest place, the part in the newer block has its oldest one.
    let first = bar + 1 - width;
    let clean = series[..first]
        .iter()
        .rev()
        .take_while(|value| !value.is_nan());
    let older = width - clean.count() % width;
    let old = places.iter().rfind(|&&place| place < older);
    Some(window[*old.unwrap_or(&places[0])])
}

/// The index that TA-Lib's machine tracks, started again after each NaN.
///
/// A new value that is as good takes the index; when the index leaves the
/// window, the oldest of the best values has it.
fn tracked_index(series: &[f64], width: usize, side: Side) -> Vec<f64> {
    let mut tracked = None;
    (0..series.len())
        .map(|bar| {
            let Some(window) = window(series, width, bar) else {
                return 0.0;
            };
            if holds_nan(window) {
                tracked = None;
                return f64::NAN;
            }
            let first = bar + 1 - width;
            let places = places(window, side);
            let newest_wins = places.last() == Some(&(width - 1));
            let index = match tracked {
                Some(index) if index >= first && newest_wins => bar,
                Some(index) if index >= first => index,
                _ => first + places[0],
            };
            tracked = Some(index);
            index as f64
        })
        .collect()
}

/// 100 for an extremum on the newest bar, 0 for one `period` bars ago.
fn aroon(series: &[f64], period: usize, bar: usize, side: Side) -> Option<f64> {
    let window = window(series, period + 1, bar)?;
    if holds_nan(window) {
        return Some(f64::NAN);
    }
    let newest = *places(window, side).last().unwrap();
    Some(newest as f64 * (100.0 / period as f64))
}

fn fast_k(highest: f64, lowest: f64, close: f64) -> f64 {
    let divisor = (highest - lowest) / 100.0;
    if divisor.abs() >= 1.0e-14 {
        (close - lowest) / divisor
    } else {
        0.0
    }
}

/// A new moving average, as a function that takes one value.
fn average((kind, period): Average) -> Box<dyn FnMut(f64) -> Option<f64>> {
    macro_rules! of {
        ($state:expr) => {{
            let mut state = $state.unwrap();
            Box::new(move |value| state.append(value))
        }};
    }
    if period == 1 {
        return of!(SimpleMovingAverage::new(1));
    }
    match kind {
        0 => of!(SimpleMovingAverage::new(period)),
        1 => of!(ExponentialMovingAverage::new(period)),
        2 => of!(WeightedMovingAverage::new(period)),
        3 => of!(DoubleExponentialMovingAverage::new(period)),
        4 => of!(TripleExponentialMovingAverage::new(period)),
        5 => of!(TriangularMovingAverage::new(period)),
        6 => of!(KaufmanAdaptiveMovingAverage::new(period)),
        7 => {
            let mut state = MesaAdaptiveMovingAverage::new(0.5, 0.05).unwrap();
            Box::new(move |value| state.append(value).map(|value| value.mama))
        }
        _ => of!(TripleExponentialAverage::new(period, 0.7)),
    }
}

/// The value of each bar, `None` only in the warm-up.
///
/// The averages are new after each window with a NaN: they never see bars from
/// both sides of a gap.
fn stochastic(
    [high, low, close]: [&[f64]; 3],
    width: usize,
    averages: &[Average],
    bulk: usize,
) -> Vec<Option<Row>> {
    let fresh = || averages.iter().copied().map(average).collect::<Vec<_>>();
    let lookback = width - 1
        + averages
            .iter()
            .map(|&(kind, period)| average_type(kind).lookback(period))
            .sum::<usize>();
    let mut stages = fresh();
    (0..close.len())
        .map(|bar| {
            let highest = extremum(high, width, bar, Side::Highest, bulk)?;
            let lowest = extremum(low, width, bar, Side::Lowest, bulk)?;
            let mut row = None;
            if highest.is_nan() || lowest.is_nan() {
                stages = fresh();
            } else {
                let first = fast_k(highest, lowest, close[bar]);
                let mut values = vec![first];
                for stage in &mut stages {
                    match stage(values[values.len() - 1]) {
                        Some(value) => values.push(value),
                        None => break,
                    }
                }
                if values.len() > averages.len() {
                    let last = values.len() - 1;
                    row = Some([values[last - 1], values[last], 0.0]);
                }
            }
            (bar >= lookback).then(|| row.unwrap_or([f64::NAN, f64::NAN, 0.0]))
        })
        .collect()
}

/// The RSI of the bars that have one: they are the last ones of the series.
fn relative_strength(close: &[f64], period: usize) -> Vec<f64> {
    let mut state = RelativeStrengthIndex::new(period).unwrap();
    close
        .iter()
        .filter_map(|&value| state.append(value))
        .collect()
}

/// Every bar of a class as the rules want it: `None` in the warm-up of a tick.
pub fn expected(
    class: Class,
    parameters: &Parameters,
    bars: [&[f64]; 3],
    bulk: usize,
) -> Vec<Option<Row>> {
    let [high, low, close] = bars;
    let width = parameters.period;
    let of = |series: &[f64], bar, side| extremum(series, width, bar, side, bulk);
    let each = |row: &dyn Fn(usize) -> Option<Row>| (0..close.len()).map(row).collect::<Vec<_>>();
    let single = |value: f64| [value, 0.0, 0.0];
    match class {
        Class::RollingMaximum => each(&|bar| of(close, bar, Side::Highest).map(single)),
        Class::RollingMinimum => each(&|bar| of(close, bar, Side::Lowest).map(single)),
        Class::RollingMinMax => each(&|bar| {
            Some([
                of(close, bar, Side::Lowest)?,
                of(close, bar, Side::Highest)?,
                0.0,
            ])
        }),
        Class::RollingMidpoint => each(&|bar| {
            let sum = of(close, bar, Side::Highest)? + of(close, bar, Side::Lowest)?;
            Some(single(sum * 0.5))
        }),
        Class::RollingMidprice => each(&|bar| {
            let sum = of(high, bar, Side::Highest)? + of(low, bar, Side::Lowest)?;
            Some(single(sum * 0.5))
        }),
        Class::Donchian => each(&|bar| {
            let upper = of(high, bar, Side::Highest)?;
            let lower = of(low, bar, Side::Lowest)?;
            Some([upper, lower, (upper + lower) * 0.5])
        }),
        Class::WilliamsPercentR => each(&|bar| {
            let highest = of(high, bar, Side::Highest)?;
            let lowest = of(low, bar, Side::Lowest)?;
            let range = highest - lowest;
            Some(single(if highest.is_nan() || lowest.is_nan() {
                f64::NAN
            } else if range > 0.0 {
                -100.0 * (highest - close[bar]) / range
            } else {
                0.0
            }))
        }),
        Class::Aroon => each(&|bar| {
            let down = aroon(low, width, bar, Side::Lowest)?;
            Some([down, aroon(high, width, bar, Side::Highest)?, 0.0])
        }),
        Class::AroonOscillator => each(&|bar| {
            let down = aroon(low, width, bar, Side::Lowest)?;
            Some(single(aroon(high, width, bar, Side::Highest)? - down))
        }),
        Class::RollingMaximumIndex => tracked_index(close, width, Side::Highest)
            .into_iter()
            .map(|index| Some(single(index)))
            .collect(),
        Class::RollingMinimumIndex => tracked_index(close, width, Side::Lowest)
            .into_iter()
            .map(|index| Some(single(index)))
            .collect(),
        Class::RollingMinMaxIndex => tracked_index(close, width, Side::Lowest)
            .into_iter()
            .zip(tracked_index(close, width, Side::Highest))
            .map(|(lowest, highest)| Some([lowest, highest, 0.0]))
            .collect(),
        Class::FastStochasticOscillator | Class::StochasticOscillator => {
            stochastic(bars, width, &parameters.averages[..class.averages()], bulk)
        }
        Class::StochasticRelativeStrengthIndex => {
            let rsi = relative_strength(close, parameters.rsi);
            let mut rows = vec![None; close.len() - rsi.len()];
            let averages = &parameters.averages[..1];
            rows.extend(stochastic(
                [&rsi, &rsi, &rsi],
                width,
                averages,
                bulk.saturating_sub(parameters.rsi),
            ));
            rows
        }
    }
}
