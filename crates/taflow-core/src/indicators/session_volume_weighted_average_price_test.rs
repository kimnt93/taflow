use super::session_volume_weighted_average_price::SessionVolumeWeightedAveragePrice;
#[test]
fn lifecycle() {
    let mut s = SessionVolumeWeightedAveragePrice::new(0).unwrap();
    assert!(s.append(1.0, 2.0, 0.0, 1.0, 2.0, 0).is_some());
    s.reset();
    assert!(s.value().is_none());
}

#[test]
fn an_offset_does_not_leave_the_range_of_the_timestamp() {
    // The last five minutes of the range are on one local day, and so are the first.
    let minutes = 5 * 60_000_000_000;
    for (offset, first, second) in [
        (5, i64::MAX - minutes, i64::MAX),
        (-5, i64::MIN, i64::MIN + minutes),
    ] {
        let mut state = SessionVolumeWeightedAveragePrice::new(offset).unwrap();
        state.append(1.0, 1.0, 1.0, 1.0, 1.0, first);
        assert_eq!(state.append(3.0, 3.0, 3.0, 3.0, 1.0, second), Some(2.0));
    }
}
