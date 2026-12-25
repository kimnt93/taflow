use super::candle_counter_attack::CandleCounterAttack;
use super::candle_every_way_test::{mirrored, values, Cents};

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleCounterAttack::default();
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
        CandleCounterAttack::new,
        CandleCounterAttack::append,
        CandleCounterAttack::extend_slices_into,
        CandleCounterAttack::value,
        bars,
    )
}

/// The last close is exactly on the limit. `abs(a - b)` is above it by the last bit, and
/// TA-Lib 0.7.1 compares with `b + t` and `b - t`.
#[test]
fn a_close_on_the_limit_counts_as_talib_does() {
    let bars = [
        [8211, 8295, 8186, 8215],
        [8215, 8218, 8135, 8215],
        [8135, 8160, 8055, 8135],
        [8100, 8180, 8020, 8100],
        [8100, 8125, 8075, 8100],
        [8100, 8100, 8075, 8100],
        [8080, 8083, 8054, 8079],
        [8079, 8159, 8078, 8078],
        [8154, 8234, 8150, 8153],
        [8233, 8313, 8232, 8233],
        [8172, 8252, 8169, 8170],
        [8165, 8170, 8140, 8167],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
    let mirrored = values_on_every_way(&mirrored(&bars));
    assert_eq!(mirrored[bars.len() - 1], Some(-100));
}
