use super::fair_value_gap::FairValueGap;

#[test]
fn lifecycle_and_reset_are_consistent() {
    let mut state = FairValueGap::new();
    assert!(state.append(10.0, 11.0, 9.0, 10.5).is_some());
    state.reset();
    assert!(state.value().is_none());
}

#[test]
fn the_first_gap_is_on_the_third_bar() {
    let signals = |state: &mut FairValueGap| {
        [
            (10.0, 11.0, 9.0, 10.5),
            (13.0, 15.0, 12.0, 14.0),
            (17.0, 19.0, 16.0, 18.0),
        ]
        .map(|(open, high, low, close)| state.append(open, high, low, close).unwrap())
    };
    let mut state = FairValueGap::new();
    for round in ["new", "reset"] {
        let [first, second, third] = signals(&mut state);
        assert!(first.signal.is_nan() && second.signal.is_nan(), "{round}");
        assert!(second.top.is_nan() && second.bottom.is_nan(), "{round}");
        assert_eq!((third.signal, third.top, third.bottom), (1.0, 16.0, 11.0));
        state.reset();
    }
}
