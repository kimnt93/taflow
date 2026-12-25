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
