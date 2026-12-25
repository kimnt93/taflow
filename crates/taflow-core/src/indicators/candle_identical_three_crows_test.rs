use super::candle_every_way_test::{values, Cents};
use super::candle_identical_three_crows::CandleIdenticalThreeCrows;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleIdenticalThreeCrows::default();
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
        CandleIdenticalThreeCrows::new,
        CandleIdenticalThreeCrows::append,
        CandleIdenticalThreeCrows::extend_slices_into,
        CandleIdenticalThreeCrows::value,
        bars,
    )
}

/// An open is exactly on the limit. `abs(a - b)` is above it by the last bit, and
/// TA-Lib 0.7.1 compares with `b + t` and `b - t`.
#[test]
fn an_open_on_the_limit_counts_as_talib_does() {
    let bars = [
        [12659, 12739, 12598, 12599],
        [12538, 12538, 12508, 12533],
        [12508, 12536, 12428, 12533],
        [12538, 12618, 12457, 12537],
        [12462, 12463, 12459, 12463],
        [12460, 12464, 12380, 12461],
        [12459, 12550, 12434, 12550],
        [12458, 12460, 12455, 12459],
        [12453, 12462, 12452, 12459],
        [12453, 12458, 12373, 12458],
        [12457, 12460, 12453, 12453],
        [12456, 12481, 12449, 12452],
        [12452, 12477, 12445, 12448],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(-100));
}
