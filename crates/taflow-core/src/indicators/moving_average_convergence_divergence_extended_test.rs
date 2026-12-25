use super::moving_average_convergence_divergence_extended::MovingAverageConvergenceDivergenceExtended;
use crate::ma_type::MaType;

#[test]
fn extended_macd_bulk_matches_scalar() {
    let input: Vec<f64> = (0..384)
        .map(|index| 90.0 + (index as f64 * 0.11).sin() * 5.0)
        .collect();
    let mut scalar = MovingAverageConvergenceDivergenceExtended::new(
        12,
        MaType::ExponentialMovingAverage,
        26,
        MaType::ExponentialMovingAverage,
        9,
        MaType::ExponentialMovingAverage,
    )
    .unwrap();
    let mut expected = (Vec::new(), Vec::new(), Vec::new());
    for value in input.iter().copied() {
        if let Some(value) = scalar.append(value) {
            expected.0.push(value.macd);
            expected.1.push(value.signal);
            expected.2.push(value.histogram);
        } else {
            expected.0.push(f64::NAN);
            expected.1.push(f64::NAN);
            expected.2.push(f64::NAN);
        }
    }
    let mut bulk = MovingAverageConvergenceDivergenceExtended::new(
        12,
        MaType::ExponentialMovingAverage,
        26,
        MaType::ExponentialMovingAverage,
        9,
        MaType::ExponentialMovingAverage,
    )
    .unwrap();
    let mut actual = (Vec::new(), Vec::new(), Vec::new());
    bulk.extend_slices_into(&input, &mut actual.0, &mut actual.1, &mut actual.2);
    for (actual, expected) in actual.0.iter().zip(&expected.0) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
    for (actual, expected) in actual.1.iter().zip(&expected.1) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
    for (actual, expected) in actual.2.iter().zip(&expected.2) {
        assert_eq!(actual.to_bits(), expected.to_bits());
    }
}

/// With equal periods and two average types, TA-Lib 0.7.1 leaves the order: the
/// first average minus the second.
#[test]
fn equal_periods_are_not_swapped() {
    let input = [1.0, 2.0, 4.0, 3.0, 6.0, 5.0, 9.0, 8.0];
    let last = |fast, slow| {
        let mut state = MovingAverageConvergenceDivergenceExtended::new(
            3,
            fast,
            3,
            slow,
            2,
            MaType::SimpleMovingAverage,
        )
        .unwrap();
        let mut history = (Vec::new(), Vec::new(), Vec::new());
        state.extend_slices_into(&input, &mut history.0, &mut history.1, &mut history.2);
        let bulk = state.value().unwrap();
        state.reset();
        let ticked = input.map(|price| state.append(price))[7].unwrap();
        assert_eq!(bulk, ticked);
        assert_eq!(history.0[7], bulk.macd);
        bulk.macd
    };
    let (simple, exponential) = (
        MaType::SimpleMovingAverage,
        MaType::ExponentialMovingAverage,
    );
    assert!((last(exponential, simple) - 1.0 / 12.0).abs() < 1e-12);
    assert!((last(simple, exponential) + 1.0 / 12.0).abs() < 1e-12);
}
