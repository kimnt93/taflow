use super::rolling_kelly_criterion::RollingKellyCriterion;

#[test]
fn scalar_replay_and_reset_are_invariant() {
    let values = [1.0, -1.0, 2.0];
    let mut state = RollingKellyCriterion::new(3).unwrap();

    assert_eq!(state.append(values[0]), None);
    assert_eq!(state.append(values[1]), None);
    let expected = state.append(values[2]);
    assert!(expected.is_some());
    assert_eq!(state.value(), expected);

    state.reset();
    assert_eq!(state.value(), None);
    assert_eq!(state.append(values[0]), None);
    assert_eq!(state.append(values[1]), None);
    assert_eq!(state.append(values[2]), expected);
}

#[test]
fn a_missing_observation_has_no_value_and_leaves_the_window() {
    let mut state = RollingKellyCriterion::new(2).unwrap();
    state.append(1.0);
    assert_eq!(state.append(2.0), Some(1.0));
    for missing in [f64::NAN, f64::INFINITY] {
        assert_eq!(state.append(missing), None);
        assert_eq!(state.value(), None);
    }
    assert_eq!(state.append(3.0), Some(1.0));
    assert_eq!(state.value(), Some(1.0));
}
