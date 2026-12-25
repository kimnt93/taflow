use super::candle_every_way_test::{values, Cents};
use super::candle_stick_sandwich::CandleStickSandwich;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleStickSandwich::new();
    for index in 0..16 {
        let price = 100.0 + index as f64;
        state.append(price, price + 2.0, price - 2.0, price + 0.5);
    }
    state.reset();
    assert_eq!(state.value(), None);
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleStickSandwich::new,
        CandleStickSandwich::append,
        CandleStickSandwich::extend_slices_into,
        CandleStickSandwich::value,
        bars,
    )
}

/// The last close is exactly on the limit. `abs(a - b)` is above it by the last bit, and
/// TA-Lib 0.7.1 compares with `b + t` and `b - t`.
#[test]
fn a_close_on_the_limit_counts_as_talib_does() {
    let bars = [
        [3996, 4026, 3987, 3996],
        [3996, 3997, 3996, 3996],
        [3996, 4000, 3881, 3885],
        [3959, 3963, 3848, 3922],
        [3885, 3907, 3881, 3903],
        [3881, 3882, 3850, 3879],
        [3884, 3914, 3884, 3885],
        [3884, 3884, 3852, 3882],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
}
