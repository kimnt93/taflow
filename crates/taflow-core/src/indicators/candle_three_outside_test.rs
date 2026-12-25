use super::candle_every_way_test::{values, Cents};
use super::candle_three_outside::CandleThreeOutside;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleThreeOutside::new();
    for index in 0..16 {
        let price = 100.0 + index as f64;
        state.append(price, price + 2.0, price - 2.0, price + 0.5);
    }
    state.reset();
    assert_eq!(state.value(), None);
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleThreeOutside::new,
        CandleThreeOutside::append,
        CandleThreeOutside::extend_slices_into,
        CandleThreeOutside::value,
        bars,
    )
}

/// The body of the second bar against a first body from 100 to 110: its low end,
/// its high end, and the signals of TA-Lib 0.7.1 for a rise after a fall and for a
/// fall after a rise, each confirmed by a third bar. The comment has the place of
/// both ends.
#[test]
fn each_relation_of_the_ends_gives_the_signal_of_talib() {
    for ([low, high], signals) in [
        ([99, 109], [0, 0]),      // below, below
        ([99, 110], [0, 0]),      // below, equal
        ([99, 111], [100, -100]), // below, above
        ([100, 109], [0, 0]),     // equal, below
        ([100, 110], [0, 0]),     // equal, equal
        ([100, 111], [0, 0]),     // equal, above
        ([101, 109], [0, 0]),     // above, below
        ([101, 110], [0, 0]),     // above, equal
        ([101, 111], [0, 0]),     // above, above
    ] {
        let still = [105; 4];
        let rise = [low, high, low, high];
        let higher = [high, high + 1, high, high + 1];
        let fall = [high, high, low, low];
        let lower = [low, low, low - 1, low - 1];
        let after_fall = values_on_every_way(&[still, [110, 110, 100, 100], rise, higher]);
        let after_rise = values_on_every_way(&[still, [100, 110, 100, 110], fall, lower]);
        let got = [after_fall[3].unwrap(), after_rise[3].unwrap()];
        assert_eq!(got, signals, "a second body from {low} to {high}");
    }
}

/// The first output of TA-Lib is on the fourth bar.
#[test]
fn the_third_bar_gives_no_signal() {
    let bars = [
        [110, 110, 100, 100],
        [99, 111, 99, 111],
        [111, 112, 111, 112],
    ];
    assert_eq!(values_on_every_way(&bars), [None; 3]);
}
