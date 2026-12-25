//! Feeds a candle class in every way, for the tests of its edges.

use crate::error::TaResult;

/// Open, high, low and close in cents.
pub(super) type Cents = [i32; 4];

type Append<S> = fn(&mut S, f64, f64, f64, f64) -> Option<i32>;
type Extend<S> = fn(&mut S, &[f64], &[f64], &[f64], &[f64], &mut Vec<i32>) -> TaResult<()>;

/// Returns the value after each bar; `None` in the warm-up.
///
/// Every split of the bars into two chunks must give the same signals, with 0 in
/// the warm-up, and leave the same value.
pub(super) fn values<S>(
    new: fn() -> S,
    append: Append<S>,
    extend: Extend<S>,
    value: fn(&S) -> Option<i32>,
    bars: &[Cents],
) -> Vec<Option<i32>> {
    let price = |cents: i32| f64::from(cents) / 100.0;
    let [open, high, low, close] = [0, 1, 2, 3].map(|column| {
        bars.iter()
            .map(|bar| price(bar[column]))
            .collect::<Vec<_>>()
    });
    let mut state = new();
    let values: Vec<Option<i32>> = (0..bars.len())
        .map(|bar| append(&mut state, open[bar], high[bar], low[bar], close[bar]))
        .collect();
    assert_eq!(value(&state), values.last().copied().flatten());
    let signals: Vec<i32> = values.iter().map(|value| value.unwrap_or(0)).collect();
    for cut in 0..=bars.len() {
        let (mut state, mut got) = (new(), Vec::new());
        for part in [0..cut, cut..bars.len()] {
            extend(
                &mut state,
                &open[part.clone()],
                &high[part.clone()],
                &low[part.clone()],
                &close[part],
                &mut got,
            )
            .unwrap();
        }
        assert_eq!(got, signals, "chunks of {cut} bars and the rest");
        assert_eq!(value(&state), values.last().copied().flatten());
    }
    values
}

/// The bars with every price on the other side of the first open.
pub(super) fn mirrored(bars: &[Cents]) -> Vec<Cents> {
    let twice = 2 * bars[0][0];
    bars.iter()
        .map(|&[open, high, low, close]| [twice - open, twice - low, twice - high, twice - close])
        .collect()
}
