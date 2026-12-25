use super::rolling_linear_regression::RollingLinearRegression;
use crate::stream::StreamingIndicator;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = RollingLinearRegression::new(3).unwrap();
    assert!(state.append(1.0).is_none());
    assert!(state.append(2.0).is_none());
    assert!(state.append(3.0).is_some());
    state.reset();
    assert!(state.value().is_none());
}

#[test]
fn an_empty_chunk_keeps_the_value() {
    let mut state = RollingLinearRegression::new(3).unwrap();
    let mut history = Vec::new();
    state.extend_slice_into(&[1.0, 2.0, 3.0, 4.0], &mut history);
    state.extend_slice_into(&[], &mut history);
    assert_eq!(history.len(), 4);
    assert_eq!(state.value(), Some(history[3]));
}
