use super::minus_directional_indicator::MinusDirectionalIndicator;

fn deterministic_bars(length: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut seed = 0x6d69_6e75_735f_6469_u64;
    let mut close = Vec::with_capacity(length);
    for index in 0..length {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        close.push(100.0 + index as f64 * 0.03 + ((seed >> 11) as f64) * 1.0e-15);
    }
    let high = close
        .iter()
        .enumerate()
        .map(|(index, &value)| value + 0.5 + (index % 7) as f64 * 0.04)
        .collect();
    let low = close
        .iter()
        .enumerate()
        .map(|(index, &value)| value - 0.4 - (index % 5) as f64 * 0.03)
        .collect();
    (high, low, close)
}

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|value| value.to_bits()).collect()
}

#[test]
fn reset_replays_minus_directional_indicator() {
    let bars: Vec<(f64, f64, f64)> = (0..64)
        .map(|index| {
            (
                100.0 + index as f64,
                99.0 + index as f64,
                99.5 + index as f64,
            )
        })
        .collect();
    let mut state = MinusDirectionalIndicator::new(14).unwrap();
    let first: Vec<_> = bars
        .iter()
        .map(|&(h, l, c)| state.append(h, l, c))
        .collect();
    state.reset();
    let second: Vec<_> = bars
        .iter()
        .map(|&(h, l, c)| state.append(h, l, c))
        .collect();
    assert_eq!(first, second);
}

#[test]
fn bulk_all_chunk_splits_and_continuation_are_bitwise_identical() {
    let (high, low, close) = deterministic_bars(257);
    let mut scalar = MinusDirectionalIndicator::new(14).unwrap();
    let expected: Vec<_> = high
        .iter()
        .zip(&low)
        .zip(&close)
        .map(|((&high, &low), &close)| scalar.append(high, low, close).unwrap_or(f64::NAN))
        .collect();
    let continuation = scalar.append(110.0, 108.0, 109.0).map(f64::to_bits);

    for split in 0..=high.len() {
        let mut state = MinusDirectionalIndicator::new(14).unwrap();
        let mut actual = Vec::new();
        state
            .extend_slices_into(&high[..split], &low[..split], &close[..split], &mut actual)
            .unwrap();
        state
            .extend_slices_into(&high[split..], &low[split..], &close[split..], &mut actual)
            .unwrap();
        assert_eq!(bits(&actual), bits(&expected));
        assert_eq!(
            state.append(110.0, 108.0, 109.0).map(f64::to_bits),
            continuation
        );
    }
}

#[test]
fn bulk_rejects_misaligned_input_before_mutation() {
    let mut state = MinusDirectionalIndicator::new(14).unwrap();
    let mut output = vec![7.0];
    assert!(state
        .extend_slices_into(&[2.0], &[], &[1.5], &mut output)
        .is_err());
    assert_eq!(output, [7.0]);
    assert_eq!(state.value(), None);
}

/// A period of 1 gives the plain ratio of TA-Lib 0.7.1 and not 100 times it.
#[test]
fn a_period_of_one_gives_the_ratio_of_talib() {
    let high = [10.0, 12.0, 12.0, 11.0, 11.0];
    let low = [8.0, 9.0, 9.0, 6.0, 6.0];
    let close = [9.0, 11.0, 10.0, 7.0, 6.0];
    let wanted = [0.0, 0.0, 3.0 / 5.0, 0.0];
    let mut state = MinusDirectionalIndicator::new(1).unwrap();
    let ticked: Vec<_> = (0..5)
        .map(|bar| state.append(high[bar], low[bar], close[bar]))
        .collect();
    assert_eq!(ticked[0], None);
    assert_eq!(ticked[1..], wanted.map(Some));
    for cut in 0..=5 {
        state.reset();
        let mut history = Vec::new();
        for part in [0..cut, cut..5] {
            let (high, low, close) = (&high[part.clone()], &low[part.clone()], &close[part]);
            state
                .extend_slices_into(high, low, close, &mut history)
                .unwrap();
        }
        assert!(history[0].is_nan());
        assert_eq!(history[1..], wanted);
        assert_eq!(state.value(), ticked[4]);
    }
}

/// The history in bulk, in two chunks and bar by bar, which must agree.
fn on_every_way(bars: &[[f64; 3]], period: usize) -> Vec<f64> {
    let [high, low, close] = [0, 1, 2].map(|column| {
        let prices = bars.iter().map(|bar| bar[column]);
        prices.collect::<Vec<_>>()
    });
    let mut state = MinusDirectionalIndicator::new(period).unwrap();
    let ticked: Vec<f64> = (0..bars.len())
        .map(|bar| state.append(high[bar], low[bar], close[bar]))
        .map(|value| value.unwrap_or(f64::NAN))
        .collect();
    for cut in [0, bars.len() / 2, bars.len()] {
        state.reset();
        let mut history = Vec::new();
        for part in [0..cut, cut..bars.len()] {
            let (high, low, close) = (&high[part.clone()], &low[part.clone()], &close[part]);
            state
                .extend_slices_into(high, low, close, &mut history)
                .unwrap();
        }
        let bits = |values: &[f64]| values.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&history), bits(&ticked), "a cut at {cut}");
    }
    ticked
}

/// TA-Lib 0.7.1 takes a true range below 1e-14 as none: one step of the last bit at a
/// price of 10.1 is less.
#[test]
fn the_least_range_is_that_of_talib() {
    let above = f64::from_bits(10.1_f64.to_bits() + 1);
    assert_eq!(on_every_way(&[[above; 3], [above, 10.1, 10.1]], 1)[1], 0.0);
    let below = f64::from_bits(1e-14_f64.to_bits() - 1);
    for (period, whole) in [(1, 1.0), (2, 100.0), (14, 100.0)] {
        for (range, wanted) in [(below, 0.0), (1e-14, whole)] {
            let mut bars = vec![[range; 3]; period];
            bars.push([range, 0.0, 0.0]);
            let history = on_every_way(&bars, period);
            assert_eq!(
                history[period], wanted,
                "period {period}, a range of {range:e}"
            );
        }
    }
}

/// The smoothed range of a market that stands still falls below that limit in the end:
/// with a period of 14 on still bar 489, as in TA-Lib 0.7.1.
#[test]
fn a_long_standstill_ends_at_zero() {
    let mut bars: Vec<_> = (0..30)
        .map(|bar| 100.0 + f64::from(bar * 5 % 7))
        .map(|close| [close + 1.0, close - 1.0, close])
        .collect();
    bars.extend([[bars[29][2]; 3]; 600]);
    let history = on_every_way(&bars, 14);
    assert!((history[29 + 488] - 34.48062685053725).abs() < 1e-9);
    assert!(history[29 + 489..].iter().all(|&value| value == 0.0));
}
