use super::ultimate_oscillator::UltimateOscillator;

#[test]
fn scalar_bulk_and_reset_are_invariant() {
    let high: Vec<f64> = (0..128)
        .map(|i| 100.0 + i as f64 * 0.2 + (i as f64).sin())
        .collect();
    let low: Vec<f64> = high.iter().map(|x| x - 2.0).collect();
    let close: Vec<f64> = high.iter().map(|x| x - 0.7).collect();
    let mut scalar = UltimateOscillator::new(7, 14, 28).unwrap();
    let scalar_out: Vec<f64> = high
        .iter()
        .zip(&low)
        .zip(&close)
        .map(|((&h, &l), &c)| scalar.append(h, l, c).unwrap_or(f64::NAN))
        .collect();
    let mut bulk = UltimateOscillator::new(7, 14, 28).unwrap();
    let mut bulk_out = Vec::new();
    bulk.extend_slices_into(&high, &low, &close, &mut bulk_out)
        .unwrap();
    for (a, b) in scalar_out.iter().zip(&bulk_out) {
        assert!(a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()));
    }
    assert_eq!(
        scalar.value().map(f64::to_bits),
        bulk.value().map(f64::to_bits)
    );
    bulk.reset();
    assert_eq!(bulk.value(), None);
}

/// TA-Lib 0.7.1 gives the largest weight to the shortest period, in any order.
#[test]
fn the_order_of_the_periods_does_not_matter() {
    let close = [1.0, 2.0, 4.0, 3.0, 6.0, 5.0, 9.0, 8.0];
    let high = close.map(|price| price + 1.0);
    let low = close.map(|price| price - 1.0);
    let wanted = [
        66.23376623376623,
        65.04329004329004,
        71.48565719994292,
        69.75405546834119,
    ];
    let history = |[first, second, third]: [usize; 3]| {
        let mut output = Vec::new();
        UltimateOscillator::new(first, second, third)
            .unwrap()
            .extend_slices_into(&high, &low, &close, &mut output)
            .unwrap();
        output[4..].to_vec()
    };
    let sorted = history([2, 3, 4]);
    for (got, wanted) in sorted.iter().zip(wanted) {
        assert!((got - wanted).abs() < 1e-12, "{got} and {wanted}");
    }
    for periods in [[2, 4, 3], [3, 2, 4], [3, 4, 2], [4, 2, 3], [4, 3, 2]] {
        assert_eq!(history(periods), sorted, "{periods:?}");
    }
}

/// The history on every split into two chunks and bar by bar, which must agree.
fn on_every_way(bars: &[[f64; 3]], [first, second, third]: [usize; 3]) -> Vec<f64> {
    let [high, low, close] = [0, 1, 2].map(|column| {
        let prices = bars.iter().map(|bar| bar[column]);
        prices.collect::<Vec<_>>()
    });
    let mut state = UltimateOscillator::new(first, second, third).unwrap();
    let ticked: Vec<f64> = (0..bars.len())
        .map(|bar| state.append(high[bar], low[bar], close[bar]))
        .map(|value| value.unwrap_or(f64::NAN))
        .collect();
    for cut in 0..=bars.len() {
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
        assert_eq!(
            state.value().unwrap_or(f64::NAN).to_bits(),
            bits(&ticked)[bars.len() - 1]
        );
    }
    ticked
}

/// The sliding sums of a still window keep a rounding error, here 2.8e-17, which
/// TA-Lib 0.7.1 takes as zero, for each of the three sums on its own.
#[test]
fn a_rounding_error_of_the_sums_is_not_a_range() {
    let bars = [0.1, 0.2, 0.4, 0.4, 0.4].map(|price| [price; 3]);
    let still = on_every_way(&bars, [2, 2, 2]);
    assert_eq!(still[2..], [100.0, 100.0, 0.0]);
    for (periods, wanted) in [([2, 2, 3], 100.0 / 7.0), ([2, 3, 3], 300.0 / 7.0)] {
        let history = on_every_way(&bars, periods);
        assert!(
            (history[4] - wanted).abs() < 1e-12,
            "{periods:?}: {history:?}"
        );
    }
    // An error of -1.4e-14 is over the limit, and TA-Lib divides by it.
    let bars = [95.5, 16.8, 41.5, 158.0, 158.0, 158.0].map(|price| [price; 3]);
    assert_eq!(on_every_way(&bars, [2, 2, 2])[5], 100.0);
}

/// TA-Lib 0.7.1 takes a range as zero when it lies strictly between -1e-14 and 1e-14.
#[test]
fn the_least_range_is_that_of_talib() {
    let below = f64::from_bits(1e-14_f64.to_bits() - 1);
    for (range, wanted) in [(below, 0.0), (1e-14, 100.0)] {
        let history = on_every_way(&[[0.0; 3], [range, 0.0, range]], [1, 1, 1]);
        assert_eq!(history[1], wanted, "a range of {range:e}");
    }
}
