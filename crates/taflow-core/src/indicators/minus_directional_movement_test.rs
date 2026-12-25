use super::minus_directional_movement::MinusDirectionalMovement;

#[test]
fn reset_replays_minus_directional_movement() {
    let bars: Vec<(f64, f64)> = (0..64)
        .map(|index| (100.0 + index as f64, 99.0 + index as f64))
        .collect();
    let mut state = MinusDirectionalMovement::new(14).unwrap();
    let first: Vec<_> = bars.iter().map(|&(h, l)| state.append(h, l)).collect();
    state.reset();
    let second: Vec<_> = bars.iter().map(|&(h, l)| state.append(h, l)).collect();
    assert_eq!(first, second);
}

/// A period of 1 has no value on the first bar, as in TA-Lib 0.7.1.
#[test]
fn a_period_of_one_starts_on_the_second_bar() {
    let high = [10.0, 12.0, 12.0, 11.0, 11.0];
    let low = [8.0, 9.0, 9.0, 6.0, 6.0];
    let wanted = [0.0, 0.0, 3.0, 0.0];
    let mut state = MinusDirectionalMovement::new(1).unwrap();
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
