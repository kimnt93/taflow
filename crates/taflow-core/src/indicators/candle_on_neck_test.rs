use super::candle_every_way_test::{values, Cents};
use super::candle_on_neck::CandleOnNeck;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleOnNeck::default();
    for index in 0..12 {
        state.append(
            100.0 + index as f64,
            102.0 + index as f64,
            98.0 + index as f64,
            101.0 + index as f64,
        );
    }
    state.reset();
    assert_eq!(state.value(), None);
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleOnNeck::new,
        CandleOnNeck::append,
        CandleOnNeck::extend_slices_into,
        CandleOnNeck::value,
        bars,
    )
}

/// The last close is exactly on the limit. `abs(a - b)` is above it by the last bit, and
/// TA-Lib 0.7.1 compares with `b + t` and `b - t`.
#[test]
fn a_close_on_the_limit_counts_as_talib_does() {
    let bars = [
        [11645, 11646, 11645, 11646],
        [11641, 11646, 11638, 11645],
        [11585, 11669, 11585, 11589],
        [11585, 11589, 11585, 11586],
        [11649, 11740, 11648, 11740],
        [11735, 11826, 11735, 11826],
        [11781, 11784, 11780, 11781],
        [11779, 11782, 11778, 11781],
        [11773, 11798, 11770, 11771],
        [11738, 11741, 11568, 11648],
        [11573, 11576, 11482, 11482],
        [11481, 11485, 11481, 11485],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(-100));
}
