use super::candle_every_way_test::{values, Cents};
use super::candle_three_black_crows::CandleThreeBlackCrows;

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
    let mut scalar = CandleThreeBlackCrows::new();
    let expected: Vec<i32> = (0..open.len())
        .map(|index| {
            scalar
                .append(open[index], high[index], low[index], close[index])
                .unwrap_or(0)
        })
        .collect();
    let continuation = scalar.append(99.8, 100.4, 99.2, 99.4);

    for split in 0..=open.len() {
        let mut state = CandleThreeBlackCrows::new();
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

    let mut state = CandleThreeBlackCrows::new();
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
    let mut state = CandleThreeBlackCrows::new();
    let mut output = vec![17];
    assert!(state
        .extend_slices_into(&open, &high, &low[..96], &close, &mut output)
        .is_err());
    assert_eq!(output, [17]);
    assert_eq!(state.value(), None);
}

fn values_on_every_way(bars: &[Cents]) -> Vec<Option<i32>> {
    values(
        CandleThreeBlackCrows::new,
        CandleThreeBlackCrows::append,
        CandleThreeBlackCrows::extend_slices_into,
        CandleThreeBlackCrows::value,
        bars,
    )
}

/// The first crow opens above the white candle before it, which TA-Lib 0.7.1 takes
/// as long as it closes below its high.
#[test]
fn a_first_crow_may_open_above_the_candle_before() {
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
        [1000, 1052, 999, 1050],
        [1060, 1062, 1020, 1020],
        [1050, 1051, 1000, 1000],
        [1040, 1041, 980, 980],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(-100));
}

/// The bar before is black, so TA-Lib 0.7.1 gives nothing.
#[test]
fn the_bar_before_the_crows_must_be_white() {
    let bars = [
        [8780, 8841, 8777, 8840],
        [8840, 8885, 8815, 8860],
        [8860, 9070, 8850, 9060],
        [8960, 9170, 8950, 9160],
        [9060, 9270, 9050, 9260],
        [9210, 9320, 9140, 9310],
        [9180, 9190, 8950, 8960],
        [8960, 9040, 8740, 8740],
        [8680, 8901, 8680, 8900],
        [8785, 9085, 8784, 9005],
        [9010, 9090, 8789, 8790],
        [8789, 8792, 8768, 8768],
        [8784, 8785, 8762, 8763],
        [8763, 8773, 8553, 8563],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(0));
}

/// TA-Lib 0.7.1 compares the shadow of a crow with the ten bars before it. The first
/// bars of the series must not stay in that average.
#[test]
fn the_average_of_a_shadow_covers_the_ten_bars_before_it() {
    let bars = [
        [10583, 10587, 10582, 10584],
        [10583, 10584, 10503, 10583],
        [10583, 10793, 10573, 10783],
        [10683, 10893, 10673, 10883],
        [10783, 10993, 10773, 10983],
        [10933, 11043, 10863, 11033],
        [10903, 10913, 10673, 10683],
        [10673, 10673, 10666, 10669],
        [10726, 10726, 10721, 10722],
        [10662, 10665, 10661, 10661],
        [10666, 10746, 10664, 10665],
        [10666, 10667, 10666, 10666],
        [10666, 10712, 10666, 10687],
        [10687, 10697, 10477, 10487],
        [10587, 10597, 10377, 10387],
        [10487, 10497, 10277, 10287],
    ];
    let signal = values_on_every_way(&bars)[bars.len() - 1];
    assert_eq!(signal, Some(-100));
}
