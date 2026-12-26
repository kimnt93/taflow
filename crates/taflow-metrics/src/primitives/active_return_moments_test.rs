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
