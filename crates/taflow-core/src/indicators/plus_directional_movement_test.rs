use super::plus_directional_movement::PlusDirectionalMovement;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = PlusDirectionalMovement::new(3).unwrap();
    for index in 0..8 {
        state.append(101.0 + index as f64, 99.0 + index as f64);
    }
    let value = state.value();
    state.reset();
    assert_eq!(state.value(), None);
    for index in 0..8 {
        state.append(101.0 + index as f64, 99.0 + index as f64);
    }
    assert_eq!(state.value(), value);
}

/// A period of 1 has no value on the first bar, as in TA-Lib 0.7.1.
#[test]
fn a_period_of_one_starts_on_the_second_bar() {
    let high = [10.0, 12.0, 12.0, 11.0, 11.0];
    let low = [8.0, 9.0, 9.0, 6.0, 6.0];
    let wanted = [2.0, 0.0, 0.0, 0.0];
    let mut state = PlusDirectionalMovement::new(1).unwrap();
    for _ in 0..2 {
        assert_eq!(state.append(high[0], low[0]), None);
        assert_eq!(state.value(), None);
        let ticked: Vec<_> = (1..5)
            .map(|bar| state.append(high[bar], low[bar]))
            .collect();
        assert_eq!(ticked, wanted.map(Some));
        state.reset();
    }
}
