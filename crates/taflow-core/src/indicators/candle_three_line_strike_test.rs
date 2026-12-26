use super::candle_every_way_test::{mirrored, values, Cents};
use super::candle_three_line_strike::CandleThreeLineStrike;

fn inputs() -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut open = Vec::new();
    let mut high = Vec::new();
    let mut low = Vec::new();
    let mut close = Vec::new();
    for index in 0..97 {
        let center = 100.0 + (index as f64 * 0.31).sin() * 2.0 + index as f64 * 0.01;
        let o = center + (index % 5 - 2) as f64 * 0.13;
        let c = center + (index % 7 - 3) as f64 * 0.11;
        open.push(o);
        close.push(c);
        high.push(o.max(c) + 0.2 + (index % 3) as f64 * 0.02);
        low.push(o.min(c) - 0.2 - (index % 4) as f64 * 0.02);
    }
    (open, high, low, close)
}

#[test]
fn scalar_bulk_all_splits_continuation_and_reset_are_invariant() {
    let (open, high, low, close) = inputs();
    let mut scalar = CandleThreeLineStrike::new();
    let expected: Vec<i32> = (0..open.len())
        .map(|index| {
            scalar
                .append(open[index], high[index], low[index], close[index])
                .unwrap_or(0)
        })
        .collect();
    let continuation = scalar.append(99.8, 100.4, 99.2, 99.4);

    for split in 0..=open.len() {
        let mut state = CandleThreeLineStrike::new();
        let mut output = Vec::new();
        state
            .extend_slices_into(
                &open[..split],
                &high[..split],
                &low[..split],
                &close[..split],
                &mut output,
            )
            .unwrap();
        state
            .extend_slices_into(
                &open[split..],
                &high[split..],
                &low[split..],
                &close[split..],
                &mut output,
            )
            .unwrap();
        assert_eq!(output, expected);
        assert_eq!(state.value(), Some(*expected.last().unwrap()));
        assert_eq!(state.append(99.8, 100.4, 99.2, 99.4), continuation);
    }

    let mut state = CandleThreeLineStrike::new();
    let mut output = Vec::new();
    state
        .extend_slices_into(&open, &high, &low, &close, &mut output)
        .unwrap();
    state.reset();
    assert_eq!(state.value(), None);
    output.clear();
    state
        .extend_slices_into(&open, &high, &low, &close, &mut output)
        .unwrap();
    assert_eq!(output, expected);
}

#[test]
fn misaligned_bulk_rejects_before_mutation() {
    let (open, high, low, close) = inputs();
    let mut state = CandleThreeLineStrike::new();
    let mut output = vec![17];
    assert!(state
        .extend_slices_into(&open, &high, &low[..96], &close, &mut output)
        .is_err());
    assert_eq!(output, [17]);
    assert_eq!(state.value(), None);
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleThreeLineStrike::new,
        CandleThreeLineStrike::append,
        CandleThreeLineStrike::extend_slices_into,
        CandleThreeLineStrike::value,
        bars,
    )
}

/// The second candle opens a little below the body of the first: near is enough on
/// both sides.
#[test]
fn an_open_near_the_body_before_is_enough() {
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
        [1000, 1022, 998, 1020],
        [999, 1042, 998, 1040],
        [1015, 1062, 1014, 1060],
        [1070, 1072, 985, 990],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(100));
    let mirrored = values_on_every_way(&mirrored(&bars));
    assert_eq!(mirrored[bars.len() - 1], Some(-100));
}

/// The fourth candle opens on the close of the third, and must pass it.
#[test]
fn a_fourth_candle_that_touches_an_end_gives_nothing() {
    let bars = [
        [9202, 9202, 9082, 9082],
        [9082, 9227, 9002, 9202],
        [9222, 9242, 9222, 9242],
        [9162, 9184, 9159, 9183],
        [9183, 9277, 9158, 9274],
        [9229, 9309, 9137, 9138],
        [9139, 9164, 9047, 9048],
        [9048, 9073, 9002, 9027],
        [9027, 9337, 9017, 9327],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(0));
    let mirrored = values_on_every_way(&mirrored(&bars));
    assert_eq!(mirrored[bars.len() - 1], Some(0));
}

/// The fourth candle must close past the open of the first: a touch gives nothing in
/// TA-Lib 0.7.1.
#[test]
fn a_fourth_close_on_the_first_open_gives_nothing() {
    let mut before = vec![[1000, 1010, 990, 1005]; 10];
    before.extend([
        [1000, 1022, 998, 1020],
        [1010, 1042, 1008, 1040],
        [1030, 1062, 1028, 1060],
    ]);
    for (close, wanted) in [(999, 100), (1000, 0)] {
        let bars = [before.as_slice(), &[[1070, 1072, 985, close]]].concat();
        let signal = values_on_every_way(&bars)[before.len()];
        assert_eq!(signal, Some(wanted), "a close of {close}");
        let mirrored = values_on_every_way(&mirrored(&bars));
        assert_eq!(mirrored[before.len()], Some(-wanted), "a close of {close}");
    }
}
