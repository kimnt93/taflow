use super::candle_every_way_test::{values, Cents};
use super::candle_separating_lines::CandleSeparatingLines;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleSeparatingLines::default();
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
        .map(|(&open, &close)| open.max(close) + 0.6)
        .collect();
    let low: Vec<_> = open
        .iter()
        .zip(&close)
        .map(|(&open, &close)| open.min(close) - 0.5)
        .collect();
    let mut scalar = CandleSeparatingLines::new();
    let expected: Vec<_> = (0..open.len())
        .map(|i| {
            scalar
                .append(open[i], high[i], low[i], close[i])
                .unwrap_or(0)
        })
        .collect();
    let continuation = scalar.append(108.0, 109.0, 107.0, 108.5);

    for split in 0..=open.len() {
        let mut state = CandleSeparatingLines::new();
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
        CandleSeparatingLines::new,
        CandleSeparatingLines::append,
        CandleSeparatingLines::extend_slices_into,
        CandleSeparatingLines::value,
        bars,
    )
}

/// The last open is exactly on the limit. `abs(a - b)` is above it by the last bit, and
/// TA-Lib 0.7.1 compares with `b + t` and `b - t`.
#[test]
fn an_open_on_the_limit_counts_as_talib_does() {
    let bars = [
        [8708, 8789, 8683, 8709],
        [8713, 8738, 8709, 8712],
        [8710, 8792, 8630, 8712],
        [8705, 8785, 8678, 8703],
        [8704, 8709, 8704, 8706],
        [8706, 8711, 8705, 8708],
        [8708, 8735, 8705, 8710],
        [8707, 8712, 8682, 8709],
        [8687, 8689, 8662, 8689],
        [8690, 8697, 8690, 8694],
        [8690, 8715, 8689, 8690],
        [8689, 8692, 8659, 8684],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(-100));
}
