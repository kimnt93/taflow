use super::candle_every_way_test::{mirrored, values, Cents};
use super::candle_rise_fall_three_methods::CandleRiseFallThreeMethods;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleRiseFallThreeMethods::default();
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

#[test]
fn bulk_chunks_continuation_and_validation_match_scalar_replay() {
    let open: Vec<_> = (0..80)
        .map(|index| 100.0 + (index as f64 * 0.27).sin() * 4.0)
        .collect();
    let high: Vec<_> = open.iter().map(|&value| value + 1.8).collect();
    let low: Vec<_> = open.iter().map(|&value| value - 1.7).collect();
    let close: Vec<_> = open
        .iter()
        .enumerate()
        .map(|(index, &value)| value + ((index % 9) as f64 - 4.0) * 0.19)
        .collect();
    let mut scalar = CandleRiseFallThreeMethods::default();
    let expected: Vec<_> = (0..open.len())
        .map(|index| {
            scalar
                .append(open[index], high[index], low[index], close[index])
                .unwrap_or(0)
        })
        .collect();
    let continuation = scalar.append(104.0, 106.0, 102.0, 105.0);

    for split in 0..=open.len() {
        let mut chunked = CandleRiseFallThreeMethods::default();
        let mut actual = Vec::new();
        chunked
            .extend_slices_into(
                &open[..split],
                &high[..split],
                &low[..split],
                &close[..split],
                &mut actual,
            )
            .unwrap();
        chunked
            .extend_slices_into(
                &open[split..],
                &high[split..],
                &low[split..],
                &close[split..],
                &mut actual,
            )
            .unwrap();
        assert_eq!(actual, expected, "split {split}");
        assert_eq!(
            chunked.append(104.0, 106.0, 102.0, 105.0),
            continuation,
            "continuation split {split}"
        );
    }

    let mut state = CandleRiseFallThreeMethods::default();
    let mut output = vec![23];
    assert!(state
        .extend_slices_into(&open[..3], &high[..3], &low[..2], &close[..3], &mut output)
        .is_err());
    assert_eq!(output, vec![23]);
    assert_eq!(state.value(), None);
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleRiseFallThreeMethods::new,
        CandleRiseFallThreeMethods::append,
        CandleRiseFallThreeMethods::extend_slices_into,
        CandleRiseFallThreeMethods::value,
        bars,
    )
}

/// The shadows of the middle candles leave the range of the first one, and their
/// bodies do not. For TA-Lib 0.7.1 only the bodies count.
#[test]
fn the_shadows_of_the_middle_candles_do_not_count() {
    let bars = [
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1100, 990, 1010],
        [1000, 1210, 990, 1200],
        [1170, 1220, 1140, 1150],
        [1140, 1150, 1110, 1120],
        [1110, 1120, 1080, 1090],
        [1100, 1260, 1090, 1250],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
    let mirrored = values_on_every_way(&mirrored(&bars));
    assert_eq!(mirrored[bars.len() - 1], Some(-100));
}

/// The shortest series that a random search found for the same rule.
#[test]
fn a_random_series_with_long_shadows() {
    let bars = [
        [9901, 9981, 9821, 9901],
        [9902, 9903, 9822, 9902],
        [9907, 9932, 9886, 9886],
        [9886, 9911, 9785, 9865],
        [9906, 9931, 9898, 9901],
        [9843, 9868, 9835, 9838],
        [9873, 9879, 9872, 9878],
        [9879, 9904, 9874, 9874],
        [9879, 9880, 9875, 9875],
        [9875, 9875, 9854, 9855],
        [9935, 9935, 9912, 9915],
        [9924, 9953, 9923, 9928],
        [9928, 9932, 9927, 9932],
        [9933, 10017, 9908, 9937],
        [9908, 9988, 9817, 9818],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(-100));
}

/// The first small candle closes above the close of the long white one before it.
/// TA-Lib 0.7.1 compares only the closes of the small candles.
#[test]
fn the_first_small_candle_may_close_beyond_the_long_one() {
    let bars = [
        [11058, 11083, 10957, 11037],
        [11058, 11061, 11037, 11037],
        [11047, 11072, 11045, 11046],
        [11041, 11041, 11037, 11040],
        [11042, 11047, 11041, 11044],
        [10981, 11061, 10978, 10979],
        [10979, 10980, 10975, 10975],
        [10979, 11004, 10974, 10975],
        [10978, 10978, 10954, 10957],
        [10957, 10967, 10647, 10657],
        [10357, 10667, 10347, 10657],
        [10667, 10747, 10637, 10662],
        [10657, 10737, 10573, 10653],
        [10572, 10597, 10568, 10571],
        [10577, 10671, 10497, 10668],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
}
