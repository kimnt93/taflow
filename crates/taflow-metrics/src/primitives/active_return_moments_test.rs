use super::ActiveReturnMoments;
use crate::{MetricInputKind, NanPolicy, PairedMetricInputState};

/// The deviation of an excess that is always 1/64, from equity levels.
fn deviation(kind: MetricInputKind, steps: &[f64], excess: &[f64]) -> Option<f64> {
    let mut input = PairedMetricInputState::new(kind, kind, NanPolicy::Omit).unwrap();
    let mut moments = ActiveReturnMoments::default();
    let (mut primary, mut benchmark) = (vec![100.0], vec![100.0]);
    for (step, excess) in steps.iter().zip(excess) {
        primary.push(primary[primary.len() - 1] * (1.0 + step + excess));
        benchmark.push(benchmark[benchmark.len() - 1] * (1.0 + step));
    }
    input
        .extend_slices(&primary, &benchmark, |primary, benchmark| {
            moments.append(primary, benchmark);
        })
        .unwrap();
    moments.standard_deviation(&input)
}

#[test]
fn only_a_real_excess_has_a_deviation() {
    let steps = [0.03, -0.01, 2.7, 0.02, -0.4, 0.05];
    let still = [1.0 / 64.0; 6];
    assert_eq!(
        deviation(MetricInputKind::Equity, &steps, &still),
        Some(0.0)
    );
    let mut moved = still;
    moved[4] += 1.0e-13;
    assert!(deviation(MetricInputKind::Equity, &steps, &moved).unwrap() > 1.0e-14);
    // Returns have no rounding of their own: what they differ by is real.
    let mut input = PairedMetricInputState::new(
        MetricInputKind::Returns,
        MetricInputKind::Returns,
        NanPolicy::Omit,
    )
    .unwrap();
    let mut moments = ActiveReturnMoments::default();
    input
        .extend_slices(
            &[0.5, 0.5],
            &[0.25, 0.25 + 1.0e-16],
            |primary, benchmark| {
                moments.append(primary, benchmark);
            },
        )
        .unwrap();
    assert!(moments.standard_deviation(&input).unwrap() > 0.0);
}

#[test]
fn one_bar_of_a_still_excess_that_moves_is_real() {
    // Both stand still, and the primary side makes one move of 45 epsilon.
    let bars = 3_000;
    let mut input = PairedMetricInputState::new(
        MetricInputKind::Equity,
        MetricInputKind::Equity,
        NanPolicy::Omit,
    )
    .unwrap();
    let mut moments = ActiveReturnMoments::default();
    let mut primary = vec![1.0e12; bars + 1];
    primary[bars / 2..].fill(1.0e12 + 0.01);
    input
        .extend_slices(&primary, &vec![7.0; bars + 1], |primary, benchmark| {
            moments.append(primary, benchmark);
        })
        .unwrap();
    let wanted = 1.0e-14 / (bars as f64).sqrt();
    let found = moments.standard_deviation(&input).unwrap();
    assert!((found / wanted - 1.0).abs() < 0.02, "{found} {wanted}");
}

/// The rounding of a bar that grows a lot is larger than that of the others.
#[test]
fn a_still_excess_over_one_large_move_has_no_deviation() {
    for (large, place) in [(40.0, 3), (2.7, 250), (900.0, 499)] {
        let mut steps: Vec<f64> = (0..500).map(|bar| f64::from(bar % 7) / 128.0).collect();
        steps[place] = large;
        let still = vec![1.0 / 64.0; steps.len()];
        let found = deviation(MetricInputKind::Equity, &steps, &still);
        assert_eq!(found, Some(0.0), "{large}");
    }
}

#[test]
fn a_variance_that_overflows_is_not_zero() {
    let kinds = [MetricInputKind::Returns, MetricInputKind::LogReturns];
    let of = |input: &PairedMetricInputState, pairs: [(f64, f64); 2]| {
        let mut moments = ActiveReturnMoments::default();
        for (primary, benchmark) in pairs {
            moments.append(primary, benchmark);
        }
        moments.standard_deviation(input).unwrap()
    };
    let pairs = [(1.7e308, 0.1), (0.0, 1.7e308)];
    for kind in kinds.into_iter().chain([MetricInputKind::Equity]) {
        let input = PairedMetricInputState::new(kind, kind, NanPolicy::Omit).unwrap();
        assert!(of(&input, pairs).is_nan(), "{kind:?}");
    }
}
