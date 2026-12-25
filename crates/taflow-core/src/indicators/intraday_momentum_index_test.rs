use super::intraday_momentum_index::IntradayMomentumIndex;

#[test]
fn reset_replay_matches() {
    let open: Vec<f64> = (0..64).map(|index| 100.0 + index as f64).collect();
    let close: Vec<f64> = open.iter().map(|value| value + 1.0).collect();
    let mut state = IntradayMomentumIndex::new(14).unwrap();
    let mut output = Vec::new();
    state.extend_slice_into(&open, &close, &mut output).unwrap();
    let final_value = state.value();
    state.reset();
    let mut replay = Vec::new();
    state.extend_slice_into(&open, &close, &mut replay).unwrap();
    for (left, right) in output.iter().zip(replay) {
        assert_eq!(left.to_bits(), right.to_bits());
    }
    assert_eq!(state.value(), final_value);
}

/// Without any body in the window the index is 0 / 0: NaN in TA-Lib 0.7.1.
#[test]
fn a_window_without_any_move_gives_nan() {
    let open = [1.0, 2.0, 3.0, 3.0, 3.0, 4.0];
    let close = [2.0, 1.5, 3.0, 3.0, 3.0, 5.0];
    let mut state = IntradayMomentumIndex::new(2).unwrap();
    let mut history = Vec::new();
    state
        .extend_slice_into(&open, &close, &mut history)
        .unwrap();
    assert!((history[1] - 100.0 / 1.5).abs() < 1e-12);
    assert_eq!([history[2], history[5]], [0.0, 100.0]);
    assert!(history[3].is_nan() && history[4].is_nan());
    state.reset();
    for bar in 0..5 {
        state.append(open[bar], close[bar]);
    }
    assert!(state.value().is_some_and(f64::is_nan));
}

/// 0.1 + 0.2 - 0.1 - 0.2 is not 0, so the sums of a still window are not 0 either.
#[test]
fn a_rounding_error_of_the_sums_is_not_a_move() {
    let open = [0.0; 5];
    let close = [0.1, 0.2, 0.0, 0.0, 0.0];
    let mut history = Vec::new();
    IntradayMomentumIndex::new(2)
        .unwrap()
        .extend_slice_into(&open, &close, &mut history)
        .unwrap();
    assert!(history[3].is_nan() && history[4].is_nan());
}
