use super::average_daily_range::AverageDailyRange;
#[test]
fn lifecycle() {
    let mut s = AverageDailyRange::new(2, 0).unwrap();
    s.append(1.0, 3.0, 1.0, 2.0, 1.0, 0);
    assert!(s
        .append(2.0, 4.0, 2.0, 3.0, 1.0, 86_400_000_000_000)
        .is_some());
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
        let mut state = AverageDailyRange::new(2, offset).unwrap();
        state.append(1.0, 3.0, 1.0, 2.0, 1.0, first);
        assert_eq!(state.append(2.0, 4.0, 2.0, 3.0, 1.0, second), None);
    }
}
