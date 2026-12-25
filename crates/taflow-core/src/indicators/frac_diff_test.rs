use super::FracDiff;
use crate::error::TaError;

#[test]
fn frac_diff_warms_and_resets() {
    let mut state = FracDiff::new(0.5, 1e-3).unwrap();
    let input: Vec<f64> = (1..=128).map(f64::from).collect();
    let first: Vec<f64> = input
        .iter()
        .map(|&v| state.append(v).unwrap_or(f64::NAN))
        .collect();
    assert!(first.iter().any(|v| v.is_finite()));
    assert_eq!(
        state.value().map(f64::to_bits),
        first.last().copied().map(f64::to_bits)
    );
    state.reset();
    let second: Vec<f64> = input
        .iter()
        .map(|&v| state.append(v).unwrap_or(f64::NAN))
        .collect();
    assert_eq!(
        first.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
        second.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn weights_above_the_limit_are_refused() {
    let needed = FracDiff::build_weights(0.5, 1e-2, usize::MAX)
        .unwrap()
        .len();
    assert_eq!(
        FracDiff::build_weights(0.5, 1e-2, needed).unwrap().len(),
        needed
    );
    let error = FracDiff::build_weights(0.5, 1e-2, needed - 1).unwrap_err();
    assert!(
        matches!(&error, TaError::InvalidParameter { name: "d/threshold", value, .. } if value == "0.5/0.01"),
        "{error}"
    );
}

#[test]
fn weights_that_overflow_are_refused() {
    // The small limit ends the loop, also if the check for overflow were gone.
    let error = FracDiff::build_weights(1e200, 1e-2, 10).unwrap_err();
    assert!(
        matches!(&error, TaError::InvalidParameter { name: "d", .. }),
        "{error}"
    );
}
