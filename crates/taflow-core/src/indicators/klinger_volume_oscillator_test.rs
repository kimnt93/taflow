use super::klinger_volume_oscillator::KlingerVolumeOscillator;

#[test]
fn bulk_and_reset_replay_match_scalar_state() {
    let high: Vec<f64> = (0..128).map(|index| 100.0 + index as f64 + 1.0).collect();
    let low: Vec<f64> = high.iter().map(|value| value - 2.0).collect();
    let close: Vec<f64> = high.iter().map(|value| value - 1.0).collect();
    let volume: Vec<f64> = (0..128).map(|index| 1000.0 + index as f64).collect();
    let mut state = KlingerVolumeOscillator::new(5, 8, 3).unwrap();
    let mut oscillator = Vec::new();
    let mut signal = Vec::new();
    state
        .extend_slice_into(&high, &low, &close, &volume, &mut oscillator, &mut signal)
        .unwrap();
    let final_value = state.value();
    state.reset();
    let mut replay_oscillator = Vec::new();
    let mut replay_signal = Vec::new();
    state
        .extend_slice_into(
            &high,
            &low,
            &close,
            &volume,
            &mut replay_oscillator,
            &mut replay_signal,
        )
        .unwrap();
    assert_eq!(oscillator.len(), replay_oscillator.len());
    assert_eq!(signal.len(), replay_signal.len());
    for (left, right) in oscillator.iter().zip(replay_oscillator) {
        assert_eq!(left.to_bits(), right.to_bits());
    }
    for (left, right) in signal.iter().zip(replay_signal) {
        assert_eq!(left.to_bits(), right.to_bits());
    }
    assert_eq!(state.value(), final_value);
}

#[test]
fn the_value_has_the_oscillator_before_the_signal() {
    let mut state = KlingerVolumeOscillator::new(1, 2, 3).unwrap();
    let mut values = Vec::new();
    for index in 0..6 {
        let price = 10.0 + f64::from(index);
        let value = state.append(price + 1.0, price - 1.0, price, 100.0);
        assert_eq!(value.is_none(), state.value().is_none());
        values.push(value);
    }
    // The first bar has no force, and the slow average needs two of them.
    assert_eq!(values[..2], [None, None]);
    for value in &values[2..4] {
        let value = value.unwrap();
        assert!(value.oscillator.is_finite() && value.signal.is_nan());
    }
    for value in &values[4..] {
        assert!(value.unwrap().signal.is_finite());
    }
}

#[test]
fn an_infinite_oscillator_is_a_value_too() {
    let mut state = KlingerVolumeOscillator::new(1, 2, 3).unwrap();
    // Each force is finite, and the sum of two in the slow average is not.
    for price in [12.0, 11.0, 10.0] {
        state.append(price, price, price, 1.2e306);
    }
    assert!(state.outputs().0.is_infinite());
    assert_eq!(
        state.value().map(|value| value.oscillator),
        Some(state.outputs().0)
    );
}
