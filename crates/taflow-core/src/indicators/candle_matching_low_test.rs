use super::candle_every_way_test::{values, Cents};
use super::candle_matching_low::CandleMatchingLow;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleMatchingLow::default();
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
        CandleMatchingLow::new,
        CandleMatchingLow::append,
        CandleMatchingLow::extend_slices_into,
        CandleMatchingLow::value,
        bars,
    )
}

/// The last close is exactly on the limit. `abs(a - b)` is above it by the last bit, and
/// TA-Lib 0.7.1 compares with `b + t` and `b - t`.
#[test]
fn a_close_on_the_limit_counts_as_talib_does() {
    let bars = [
        [12388, 12388, 12287, 12367],
        [12347, 12371, 12347, 12368],
        [12417, 12439, 12337, 12438],
        [12438, 12484, 12437, 12459],
        [12437, 12483, 12357, 12458],
        [12436, 12439, 12410, 12435],
        [12440, 12440, 12439, 12439],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
}
