use super::plus_directional_indicator::PlusDirectionalIndicator;

#[test]
fn lifecycle_and_reset_are_causal() {
    let mut state = PlusDirectionalIndicator::new(3).unwrap();
    for index in 0..8 {
        state.append(
            101.0 + index as f64,
            99.0 + index as f64,
            100.0 + index as f64,
        );
    }
    let value = state.value();
    state.reset();
    assert_eq!(state.value(), None);
    for index in 0..8 {
        state.append(
            101.0 + index as f64,
            99.0 + index as f64,
            100.0 + index as f64,
        );
    }
    assert_eq!(state.value(), value);
}

/// A period of 1 gives the plain ratio of TA-Lib 0.7.1 and not 100 times it.
#[test]
fn a_period_of_one_gives_the_ratio_of_talib() {
    let high = [10.0, 12.0, 12.0, 11.0, 11.0];
    let low = [8.0, 9.0, 9.0, 6.0, 6.0];
    let close = [9.0, 11.0, 10.0, 7.0, 6.0];
    let wanted = [2.0 / 3.0, 0.0, 0.0, 0.0];
    let mut state = PlusDirectionalIndicator::new(1).unwrap();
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
            state.extend_slices_into(high, low, close, &mut history);
        }
        assert!(history[0].is_nan());
        assert_eq!(history[1..], wanted);
        assert_eq!(state.value(), ticked[4]);
    }
}
