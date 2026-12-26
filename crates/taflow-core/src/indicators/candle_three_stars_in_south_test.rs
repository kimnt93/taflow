use super::candle_every_way_test::{values, Cents};
use super::candle_three_stars_in_south::CandleThreeStarsInSouth;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleThreeStarsInSouth::new();
    for index in 0..48 {
        let price = 100.0 + index as f64;
        state.append(price, price + 2.0, price - 2.0, price + 0.5);
    }
    state.reset();
    assert_eq!(state.value(), None);
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleThreeStarsInSouth::new,
        CandleThreeStarsInSouth::append,
        CandleThreeStarsInSouth::extend_slices_into,
        CandleThreeStarsInSouth::value,
        bars,
    )
}

/// The second candle has a higher low than the first, as in TA-Lib 0.7.1.
#[test]
fn the_low_of_the_second_candle_is_higher() {
    let bars = [
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1000, 1010, 990, 1005],
        [1100, 1105, 1010, 1060],
        [1090, 1090, 1030, 1055],
        [1050, 1050, 1049, 1049],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
}

/// The second candle has a lower low than the first.
#[test]
fn a_lower_low_of_the_second_candle_gives_nothing() {
    let bars = [
        [7464, 8064, 7454, 7614],
        [7614, 7644, 7614, 7644],
        [7629, 7675, 7549, 7650],
        [7651, 7672, 7626, 7672],
        [7732, 7823, 7729, 7822],
        [7732, 7823, 7732, 7822],
        [7732, 7847, 7731, 7822],
        [7822, 7912, 7742, 7912],
        [7972, 7972, 7797, 7822],
        [7972, 8052, 7797, 7822],
        [7822, 7822, 7172, 7522],
        [7722, 7732, 7122, 7572],
        [7572, 7572, 7542, 7542],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(0));
}

/// The signal when the second candle is `second`; the other bars stay.
fn signal_with(second: Cents) -> Option<i32> {
    let mut bars = vec![[1000, 1010, 990, 1005]; 10];
    bars.extend([[1100, 1105, 1010, 1060], second, [1070, 1070, 1069, 1069]]);
    values_on_every_way(&bars)[bars.len() - 1]
}

/// TA-Lib 0.7.1 wants more than a very short lower shadow of the second candle.
#[test]
fn the_second_candle_needs_a_lower_shadow() {
    assert_eq!(signal_with([1090, 1090, 1040, 1058]), Some(100));
    assert_eq!(signal_with([1090, 1090, 1057, 1058]), Some(0));
}

/// The body of the first candle is 40 long, and TA-Lib 0.7.1 wants a shorter second.
#[test]
fn the_second_body_is_shorter_than_the_first() {
    assert_eq!(signal_with([1104, 1104, 1040, 1065]), Some(100));
    assert_eq!(signal_with([1105, 1105, 1040, 1065]), Some(0));
}

/// After a huge high the sums forget the small ranges, and the shadow of the
/// third candle is no longer very short: 0, as TA-Lib 0.7.1 gives. A sum that
/// bulk builds again from the last bars would give 100.
#[test]
fn a_huge_price_stays_in_the_sums_of_the_bulk_run() {
    let mut bars = vec![[10.0, 10.1, 9.9, 10.05]; 30];
    bars.extend([[11.0, 11.05, 10.1, 10.6], [10.9, 10.9, 10.4, 10.58]]);
    bars.push([10.7, 10.7, 10.67, 10.69]);
    for (high, signal) in [(10.1, 100), (1e18, 0)] {
        bars[5][1] = high;
        let [open, high, low, close] =
            [0, 1, 2, 3].map(|k| bars.iter().map(|bar| bar[k]).collect::<Vec<_>>());
        for cut in 0..=bars.len() {
            let (mut state, mut scores) = (CandleThreeStarsInSouth::new(), Vec::new());
            for part in [0..cut, cut..bars.len()] {
                let [o, h, l, c] = [&open, &high, &low, &close].map(|all| &all[part.clone()]);
                state.extend_slices_into(o, h, l, c, &mut scores).unwrap();
            }
            assert_eq!(scores[bars.len() - 1], signal, "a cut at {cut}");
        }
    }
}
