use super::candle_every_way_test::{values, Cents};
use super::candle_harami_cross::CandleHaramiCross;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = CandleHaramiCross::default();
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
    let mut scalar = CandleHaramiCross::new();
    let expected: Vec<_> = (0..open.len())
        .map(|i| {
            scalar
                .append(open[i], high[i], low[i], close[i])
                .unwrap_or(0)
        })
        .collect();
    let continuation = scalar.append(108.0, 109.0, 107.0, 108.5);

    for split in 0..=open.len() {
        let mut state = CandleHaramiCross::new();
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
        CandleHaramiCross::new,
        CandleHaramiCross::append,
        CandleHaramiCross::extend_slices_into,
        CandleHaramiCross::value,
        bars,
    )
}

/// The body of the second bar against a long first body from 1000 to 1040: its low
/// end, its high end, and the signals of TA-Lib 0.7.1 after a fall and after a
/// rise. The comment has the place of both ends. The direction of the second bar
/// does not matter.
#[test]
fn each_relation_of_the_ends_gives_the_signal_of_talib() {
    let bar = |open: i32, close: i32| {
        let shadow = 250;
        [
            open,
            open.max(close) + shadow,
            open.min(close) - shadow,
            close,
        ]
    };
    for ([low, high], signals) in [
        ([999, 1039], [0, 0]),       // below, below
        ([999, 1040], [0, 0]),       // below, equal
        ([999, 1041], [0, 0]),       // below, above
        ([1000, 1039], [80, -80]),   // equal, below
        ([1000, 1040], [80, -80]),   // equal, equal
        ([1000, 1041], [0, 0]),      // equal, above
        ([1001, 1039], [100, -100]), // above, below
        ([1001, 1040], [80, -80]),   // above, equal
        ([1001, 1041], [0, 0]),      // above, above
    ] {
        for (open, close) in [(low, high), (high, low)] {
            let got = [(1040, 1000), (1000, 1040)].map(|(first_open, first_close)| {
                let mut bars = vec![bar(1000, 1044); 10];
                bars[0] = bar(1000, 1000);
                bars.push(bar(first_open, first_close));
                bars.push(bar(open, close));
                values_on_every_way(&bars)[11].unwrap()
            });
            assert_eq!(got, signals, "a second body from {open} to {close}");
        }
    }
}
