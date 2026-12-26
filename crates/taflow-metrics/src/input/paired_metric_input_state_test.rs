use super::{MetricInputKind, NanPolicy, PairedMetricInputState};
use approx::assert_relative_eq;

#[test]
fn omits_nan_pairs_without_advancing_either_equity_path() {
    let mut state = PairedMetricInputState::new(
        MetricInputKind::Equity,
        MetricInputKind::Equity,
        NanPolicy::Omit,
    )
    .unwrap();
    assert_eq!(state.append(100.0, 200.0).unwrap(), None);
    assert_eq!(state.append(110.0, f64::NAN).unwrap(), None);
    let (primary, benchmark) = state.append(120.0, 220.0).unwrap().unwrap();
    assert_relative_eq!(primary, 0.2);
    assert_relative_eq!(benchmark, 0.1);
    assert_eq!(state.len(), 1);
}

#[test]
fn errors_and_length_mismatch_are_transactional() {
    let mut state = PairedMetricInputState::new(
        MetricInputKind::Returns,
        MetricInputKind::Returns,
        NanPolicy::Raise,
    )
    .unwrap();
    assert!(state.append(0.1, f64::NAN).is_err());
    assert!(state.is_empty());
    assert!(state.extend_slices(&[0.1, 0.2], &[0.1], |_, _| {}).is_err());
    assert!(state.is_empty());
    assert_eq!(state.append(0.1, 0.2).unwrap(), Some((0.1, 0.2)));
}

#[test]
fn rejects_different_semantic_domains() {
    assert!(PairedMetricInputState::new(
        MetricInputKind::Returns,
        MetricInputKind::Equity,
        NanPolicy::Omit,
    )
    .is_err());
}

#[test]
fn a_refused_benchmark_leaves_the_primary_side_open() {
    let mut state = PairedMetricInputState::unbound(NanPolicy::Omit);
    let pnl = |initial_capital| MetricInputKind::PeriodPnl { initial_capital };
    assert!(state.bind(pnl(100.0), pnl(0.0)).is_err());
    state
        .bind(MetricInputKind::Returns, MetricInputKind::Returns)
        .unwrap();
}

#[test]
fn a_gain_beside_a_missing_benchmark_is_no_capital() {
    let kind = |initial_capital| MetricInputKind::PeriodPnl { initial_capital };
    let mut state = PairedMetricInputState::new(kind(100.0), kind(100.0), NanPolicy::Omit).unwrap();
    // The pair with the 50 is left out, so there are 100 to lose and not 150.
    let mut consumed = 0;
    let refused = state.extend_slices(&[50.0, 1.0, -120.0], &[f64::NAN, 1.0, 1.0], |_, _| {
        consumed += 1;
    });
    assert!(refused.is_err());
    assert_eq!((state.len(), consumed), (0, 0));
}
