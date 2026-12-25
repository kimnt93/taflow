use super::candle_engulfing::CandleEngulfing;
use super::candle_every_way_test::{values, Cents};

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleEngulfing::default();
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
        CandleEngulfing::new,
        CandleEngulfing::append,
        CandleEngulfing::extend_slices_into,
        CandleEngulfing::value,
        bars,
    )
}

/// The body of the second bar against a first body from 100 to 110: its low end,
/// its high end, and the signals of TA-Lib 0.7.1 for a rise after a fall and for a
/// fall after a rise. The comment has the place of both ends.
#[test]
fn each_relation_of_the_ends_gives_the_signal_of_talib() {
    for ([low, high], signals) in [
        ([99, 109], [0, 0]),      // below, below
        ([99, 110], [80, -80]),   // below, equal
        ([99, 111], [100, -100]), // below, above
        ([100, 109], [0, 0]),     // equal, below
        ([100, 110], [0, 0]),     // equal, equal
        ([100, 111], [80, -80]),  // equal, above
        ([101, 109], [0, 0]),     // above, below
        ([101, 110], [0, 0]),     // above, equal
        ([101, 111], [0, 0]),     // above, above
    ] {
        let still = [105; 4];
        let rise = [low, high, low, high];
        let fall = [high, high, low, low];
        let after_fall = values_on_every_way(&[still, [110, 110, 100, 100], rise]);
        let after_rise = values_on_every_way(&[still, [100, 110, 100, 110], fall]);
        let got = [after_fall[2].unwrap(), after_rise[2].unwrap()];
        assert_eq!(got, signals, "a second body from {low} to {high}");
    }
}

/// The first output of TA-Lib is on the third bar.
#[test]
fn the_second_bar_gives_no_signal() {
    let bars = [[110, 110, 100, 100], [99, 111, 99, 111], [120, 120, 98, 98]];
    assert_eq!(values_on_every_way(&bars), [None, None, Some(-100)]);
}
