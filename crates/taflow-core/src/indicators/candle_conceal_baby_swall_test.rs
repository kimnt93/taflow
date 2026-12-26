use super::candle_conceal_baby_swall::CandleConcealBabySwall;
use super::candle_every_way_test::{values, Cents};

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleConcealBabySwall::default();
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
        CandleConcealBabySwall::new,
        CandleConcealBabySwall::append,
        CandleConcealBabySwall::extend_slices_into,
        CandleConcealBabySwall::value,
        bars,
    )
}

/// The last candle covers the shadows of the one before, but its open is below
/// that high. TA-Lib 0.7.1 asks only for the first.
#[test]
fn the_shadows_of_the_last_candle_cover_the_one_before() {
    let bars = [
        [11598, 11598, 10948, 11298],
        [11498, 11508, 10898, 11348],
        [11348, 11348, 11318, 11318],
        [11348, 11349, 11293, 11318],
        [11293, 11293, 11293, 11293],
        [11292, 11293, 11212, 11292],
        [11292, 11317, 11289, 11292],
        [11293, 11384, 11290, 11384],
        [11324, 11404, 11322, 11323],
        [11263, 11266, 11237, 11262],
        [11202, 11202, 11197, 11200],
        [11201, 11202, 11198, 11199],
        [11195, 11220, 11192, 11193],
        [11199, 11279, 11105, 11108],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
}

/// The upper shadow of the third candle is very short, so TA-Lib 0.7.1 gives nothing.
#[test]
fn the_third_candle_needs_an_upper_shadow() {
    let bars = [
        [11956, 11956, 11933, 11936],
        [11961, 11961, 11879, 11959],
        [12021, 12101, 11906, 11931],
        [11931, 11932, 11928, 11929],
        [11991, 11992, 11904, 11929],
        [11929, 12339, 11919, 12329],
        [12389, 12399, 12349, 12359],
        [12349, 12359, 12299, 12309],
        [12329, 12339, 12279, 12289],
        [12309, 12539, 12299, 12529],
        [12534, 12535, 12530, 12530],
        [12530, 12531, 12525, 12526],
        [12525, 12528, 12521, 12524],
        [12528, 12529, 12447, 12527],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(0));
}

/// The last candle must pass the high and the low of the one before: a touch gives
/// nothing in TA-Lib 0.7.1.
#[test]
fn a_last_candle_that_touches_the_one_before_gives_nothing() {
    let before = [
        [11598, 11598, 10948, 11298],
        [11498, 11508, 10898, 11348],
        [11348, 11348, 11318, 11318],
        [11348, 11349, 11293, 11318],
        [11293, 11293, 11293, 11293],
        [11292, 11293, 11212, 11292],
        [11292, 11317, 11289, 11292],
        [11293, 11384, 11290, 11384],
        [11324, 11404, 11322, 11323],
        [11263, 11266, 11237, 11262],
        [11202, 11202, 11197, 11200],
        [11201, 11202, 11198, 11199],
        [11195, 11220, 11192, 11193],
    ];
    for (last, wanted) in [
        ([11225, 11279, 11105, 11108], 100),
        ([11220, 11220, 11105, 11108], 0),
        ([11225, 11279, 11192, 11192], 0),
    ] {
        let bars = [before.as_slice(), &[last]].concat();
        let signal = values_on_every_way(&bars)[before.len()];
        assert_eq!(signal, Some(wanted), "{last:?}");
    }
}
