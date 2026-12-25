use super::candle_every_way_test::{values, Cents};
use super::candle_three_white_soldiers::CandleThreeWhiteSoldiers;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleThreeWhiteSoldiers::default();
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
fn bulk_all_splits_and_continuation_match_scalar_replay() {
    let open: Vec<_> = (0..96).map(|i| 100.0 + i as f64 * 0.07).collect();
    let close: Vec<_> = open
        .iter()
        .enumerate()
        .map(|(i, &value)| value + (i % 9) as f64 * 0.05 - 0.2)
        .collect();
    let high: Vec<_> = open
        .iter()
        .zip(&close)
        .map(|(&o, &c)| o.max(c) + 0.6)
        .collect();
    let low: Vec<_> = open
        .iter()
        .zip(&close)
        .map(|(&o, &c)| o.min(c) - 0.5)
        .collect();
    let mut scalar = CandleThreeWhiteSoldiers::new();
    let expected: Vec<_> = (0..open.len())
        .map(|i| {
            scalar
                .append(open[i], high[i], low[i], close[i])
                .unwrap_or(0)
        })
        .collect();
    let continuation = scalar.append(108.0, 109.0, 107.0, 108.5);
    for split in 0..=open.len() {
        let mut state = CandleThreeWhiteSoldiers::new();
        let mut actual = Vec::new();
        state
            .extend_slices_into(
                &open[..split],
                &high[..split],
                &low[..split],
                &close[..split],
                &mut actual,
            )
            .unwrap();
        state
            .extend_slices_into(
                &open[split..],
                &high[split..],
                &low[split..],
                &close[split..],
                &mut actual,
            )
            .unwrap();
        assert_eq!(actual, expected);
        assert_eq!(state.append(108.0, 109.0, 107.0, 108.5), continuation);
    }
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleThreeWhiteSoldiers::new,
        CandleThreeWhiteSoldiers::append,
        CandleThreeWhiteSoldiers::extend_slices_into,
        CandleThreeWhiteSoldiers::value,
        bars,
    )
}

/// The averages for near and far end before the candle that they are compared
/// with, as in TA-Lib 0.7.1, and not one bar later.
#[test]
fn near_and_far_end_before_their_candle() {
    let bars = [
        [8276, 8327, 8196, 8326],
        [8266, 8267, 8215, 8216],
        [8211, 8214, 8117, 8120],
        [8125, 8205, 8098, 8123],
        [8038, 8041, 7958, 8040],
        [7981, 8038, 7978, 8038],
        [8039, 8064, 7957, 7982],
        [7957, 7982, 7954, 7955],
        [7960, 7985, 7958, 7958],
        [7959, 7960, 7933, 7958],
        [8018, 8023, 8015, 8023],
        [8025, 8030, 8022, 8030],
        [8035, 8126, 8010, 8125],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
}
