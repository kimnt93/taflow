//! Every way to feed a class: at once, in chunks, bar by bar, and again after a
//! reset. The value after a call must be the last one of the history.

use taflow::indicators::{CandleEngulfing, CandleHarami, CandleHaramiCross, MoneyFlowIndex};

#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

/// The columns open, high, low, close and volume.
fn columns(bars: &[Bar]) -> [Vec<f64>; 5] {
    let column = |value: fn(&Bar) -> f64| bars.iter().map(value).collect();
    [
        column(|bar| bar.open),
        column(|bar| bar.high),
        column(|bar| bar.low),
        column(|bar| bar.close),
        column(|bar| bar.volume),
    ]
}

/// The parts of `bars`; what is left after the last chunk is one more part.
fn parts<'a>(bars: &'a [Bar], chunks: &[usize]) -> Vec<&'a [Bar]> {
    let mut rest = bars;
    let mut found = Vec::new();
    for &length in chunks {
        let (part, after) = rest.split_at(length.min(rest.len()));
        found.push(part);
        rest = after;
    }
    found.push(rest);
    found
}

/// Runs a state on every way. `$bulk` and `$tick` push onto a history, and
/// `$latest` gives what the history must end with.
macro_rules! every_way {
    ($state:expr, $bars:expr, $chunks:expr, $bulk:expr, $tick:expr, $latest:expr) => {{
        let mut state = $state;
        let mut found = Vec::new();
        for replay in [false, true] {
            let way = |name: &str| format!("{name}{}", if replay { " after a reset" } else { "" });
            let mut whole = Vec::new();
            $bulk(&mut state, $bars, &mut whole);
            let mut chunked = Vec::new();
            state.reset();
            for part in parts($bars, $chunks) {
                $bulk(&mut state, part, &mut chunked);
            }
            state.reset();
            // One part in bulk, and the bars after it one by one.
            let mut continued = Vec::new();
            let start = $chunks.first().map_or(0, |&first| first.min($bars.len()));
            $bulk(&mut state, &$bars[..start], &mut continued);
            for bar in &$bars[start..] {
                $tick(&mut state, bar, &mut continued);
            }
            state.reset();
            let (mut ticked, mut values) = (Vec::new(), Vec::new());
            for bar in $bars {
                $tick(&mut state, bar, &mut ticked);
                values.push($latest(&state));
            }
            state.reset();
            found.push((way("bulk"), whole));
            found.push((way("chunks"), chunked));
            found.push((way("bulk and then append"), continued));
            found.push((way("append"), ticked));
            found.push((way("value"), values));
        }
        found
    }};
}

#[derive(Clone, Copy, Debug)]
pub enum CandleClass {
    Engulfing,
    Harami,
    HaramiCross,
}

pub const CANDLES: [CandleClass; 3] = [
    CandleClass::Engulfing,
    CandleClass::Harami,
    CandleClass::HaramiCross,
];

/// The signals of a candle class on every way; 0 in the warm-up.
pub fn candle_ways(class: CandleClass, bars: &[Bar], chunks: &[usize]) -> Vec<(String, Vec<i32>)> {
    macro_rules! candle {
        ($class:ident) => {
            every_way!(
                $class::new(),
                bars,
                chunks,
                |state: &mut $class, bars: &[Bar], out: &mut Vec<i32>| {
                    let [open, high, low, close, _] = columns(bars);
                    state
                        .extend_slices_into(&open, &high, &low, &close, out)
                        .unwrap();
                },
                |state: &mut $class, bar: &Bar, out: &mut Vec<i32>| {
                    let signal = state.append(bar.open, bar.high, bar.low, bar.close);
                    out.push(signal.unwrap_or(0));
                },
                |state: &$class| state.value().unwrap_or(0)
            )
        };
    }
    match class {
        CandleClass::Engulfing => candle!(CandleEngulfing),
        CandleClass::Harami => candle!(CandleHarami),
        CandleClass::HaramiCross => candle!(CandleHaramiCross),
    }
}

/// The Money Flow Index on every way; NaN in the warm-up.
pub fn flow_ways(period: usize, bars: &[Bar], chunks: &[usize]) -> Vec<(String, Vec<f64>)> {
    every_way!(
        MoneyFlowIndex::new(period).unwrap(),
        bars,
        chunks,
        |state: &mut MoneyFlowIndex, bars: &[Bar], out: &mut Vec<f64>| {
            let [_, high, low, close, volume] = columns(bars);
            state
                .extend_slices_into(&high, &low, &close, &volume, out)
                .unwrap();
        },
        |state: &mut MoneyFlowIndex, bar: &Bar, out: &mut Vec<f64>| {
            let value = state.append(bar.high, bar.low, bar.close, bar.volume);
            out.push(value.unwrap_or(f64::NAN));
        },
        |state: &MoneyFlowIndex| state.value().unwrap_or(f64::NAN)
    )
}
