use super::ActiveReturnMoments;
use crate::metrics::{InformationRatio, TrackingError};
use crate::{MetricInputKind, NanPolicy, PairedMetricInputState};
use approx::assert_relative_eq;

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
            moments.append(kind, primary, benchmark);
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
    let kind = MetricInputKind::Returns;
    let mut input = PairedMetricInputState::new(kind, kind, NanPolicy::Omit).unwrap();
    let mut moments = ActiveReturnMoments::default();
    input
        .extend_slices(
            &[0.5, 0.5],
            &[0.25, 0.25 + 1.0e-16],
            |primary, benchmark| {
                moments.append(kind, primary, benchmark);
            },
        )
        .unwrap();
    assert!(moments.standard_deviation(&input).unwrap() > 0.0);
}

#[test]
fn one_bar_of_a_still_excess_that_moves_is_real() {
    // Both stand still, and the primary side makes one move of 45 epsilon.
    let bars = 3_000;
    let kind = MetricInputKind::Equity;
    let mut input = PairedMetricInputState::new(kind, kind, NanPolicy::Omit).unwrap();
    let mut moments = ActiveReturnMoments::default();
    let mut primary = vec![1.0e12; bars + 1];
    primary[bars / 2..].fill(1.0e12 + 0.01);
    input
        .extend_slices(&primary, &vec![7.0; bars + 1], |primary, benchmark| {
            moments.append(kind, primary, benchmark);
        })
        .unwrap();
    let wanted = 1.0e-14 / (bars as f64).sqrt();
    let found = moments.standard_deviation(&input).unwrap();
    assert!((found / wanted - 1.0).abs() < 0.02, "{found} {wanted}");
}

/// The rounding of a bar that grows a lot is larger than that of the others.
#[test]
fn a_still_excess_over_one_large_move_has_no_deviation() {
    for (large, place) in [(40.0, 3), (2.7, 250), (900.0, 499), (900.0, 301)] {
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
    let of = |kind, input: &PairedMetricInputState, pairs: [(f64, f64); 2]| {
        let mut moments = ActiveReturnMoments::default();
        for (primary, benchmark) in pairs {
            moments.append(kind, primary, benchmark);
        }
        moments.standard_deviation(input).unwrap()
    };
    let pairs = [(1.7e308, 0.1), (0.0, 1.7e308)];
    for kind in kinds.into_iter().chain([MetricInputKind::Equity]) {
        let input = PairedMetricInputState::new(kind, kind, NanPolicy::Omit).unwrap();
        assert!(of(kind, &input, pairs).is_nan(), "{kind:?}");
    }
    // Both excesses lie within the error of 1e300, and their variance is infinite.
    let kind = MetricInputKind::Equity;
    let input = PairedMetricInputState::new(kind, kind, NanPolicy::Omit).unwrap();
    let pairs = [
        (1.0e300, 1.0e300 * (1.0 - f64::EPSILON)),
        (1.0e300, 1.0e300),
    ];
    assert_eq!(of(kind, &input, pairs), f64::INFINITY);
}

/// The tracking error and the information ratio of levels, or of the P&L of a
/// capital.
fn error_and_ratio(
    capital: Option<f64>,
    primary: &[f64],
    benchmark: &[f64],
) -> (Option<f64>, Option<f64>) {
    let mut error = TrackingError::new(1.0, false, NanPolicy::Omit).unwrap();
    let mut ratio = InformationRatio::new(1.0, false, NanPolicy::Omit).unwrap();
    if let Some(capital) = capital {
        error
            .from_pnl(primary, benchmark, capital, capital)
            .unwrap();
        ratio
            .from_pnl(primary, benchmark, capital, capital)
            .unwrap();
    } else {
        error.from_equity(primary, benchmark).unwrap();
        ratio.from_equity(primary, benchmark).unwrap();
    }
    (error.value(), ratio.value())
}

/// The large bar has a large error of its own. The bar with the move has not.
#[test]
fn a_move_beside_one_large_bar_is_real() {
    let bars = 2_500_usize;
    // Both five times as large from bar 500 on, one side a cent more from bar 1500 on.
    let level = |bar: usize| if bar < 500 { 1.0 } else { 5.0 };
    let cent = |bar: usize| if bar < 1_500 { 0.0 } else { 0.01 };
    let benchmark: Vec<f64> = (0..=bars).map(|bar| 1.0e12 * level(bar)).collect();
    let primary: Vec<f64> = (0..=bars)
        .map(|bar| (1.0e12 + cent(bar)) * level(bar))
        .collect();
    for (capital, primary, benchmark) in [
        (None, primary.clone(), benchmark.clone()),
        (Some(1.0e12), steps_of(&primary), steps_of(&benchmark)),
    ] {
        let (error, ratio) = error_and_ratio(capital, &primary, &benchmark);
        // The numbers of version 0.1.2: a move of 1e-14 over the root of the bars.
        assert_relative_eq!(error.unwrap(), 2.0e-16, max_relative = 0.01);
        assert_relative_eq!(ratio.unwrap(), 0.02, max_relative = 1.0e-9);
    }
}

fn steps_of(levels: &[f64]) -> Vec<f64> {
    levels.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// Adding a P&L between two levels to the capital may round after a large bar,
/// so its digits say what it is, and not that sum.
#[test]
fn a_still_excess_of_pnl_between_levels_has_no_deviation() {
    let growths = [5.0, 1.0, 2.0, 1.0, 2.0, 0.5, -1.0, 2.0, 0.25, 1.0];
    for capital in [168.8, 39.3, 169.56, 162.82, 168.32, 79.9] {
        let (mut primary, mut benchmark) = (vec![capital], vec![capital]);
        for (bar, growth) in growths.into_iter().cycle().take(50).enumerate() {
            let growth = if bar == 0 { growth } else { growth / 64.0 };
            primary.push(primary[bar] * (1.0 + growth + 1.0 / 64.0));
            benchmark.push(benchmark[bar] * (1.0 + growth));
        }
        let found = error_and_ratio(Some(capital), &steps_of(&primary), &steps_of(&benchmark));
        assert_eq!(found, (Some(0.0), None), "{capital}");
    }
}

/// A bar that doubles or halves the capital has a P&L as large as the smaller
/// capital. Its last place is not below that of this capital, and it says so.
#[test]
fn a_pnl_as_large_as_its_capital_may_be_between_two_levels() {
    let growths = [1.0, 2.0, 1.0, 2.0, 0.5, -1.0, 2.0, 0.25, 1.0];
    for first in [1.0, -0.5] {
        for capital in [100.74, 102.96, 103.33, 105.55, 105.92] {
            let (mut primary, mut benchmark) = (vec![capital], vec![capital]);
            for (bar, growth) in growths.into_iter().cycle().take(50).enumerate() {
                let growth = if bar == 0 { first } else { growth / 64.0 };
                primary.push(primary[bar] * (1.0 + growth + 1.0 / 64.0));
                benchmark.push(benchmark[bar] * (1.0 + growth));
            }
            let found = error_and_ratio(Some(capital), &steps_of(&primary), &steps_of(&benchmark));
            assert_eq!(found, (Some(0.0), None), "{first} {capital}");
        }
    }
}

/// A P&L of 1 is as a level, and one with more digits than its capital is not.
/// Only the side that is as a level has the error of a level.
#[test]
fn each_side_of_a_pnl_has_the_error_of_its_own_digits() {
    let bars = 60;
    // Twelve epsilon of it has no digit below its last place.
    let capital = 2.0_f64.powi(30);
    let step = 12.0 * f64::EPSILON * capital;
    let whole = vec![1.0; bars];
    let mut finer = vec![1.0e-9; bars];
    finer[30] = step;
    let wanted = 12.0 * f64::EPSILON / (bars as f64).sqrt();
    let still = vec![0.0; bars];
    for [primary, benchmark] in [[&finer, &whole], [&whole, &finer], [&finer, &still]] {
        let (error, _) = error_and_ratio(Some(capital), primary, benchmark);
        assert_relative_eq!(error.unwrap(), wanted, max_relative = 0.05);
    }
    // Two sides as levels have twice that error, and there it is rounding.
    let mut moved = whole.clone();
    moved[30] += step;
    let found = error_and_ratio(Some(capital), &moved, &whole);
    assert_eq!(found, (Some(0.0), None));
}

/// The benchmark grows fourfold on each bar and has the error of such a level,
/// 22 epsilon. That of the other side is far below one.
#[test]
fn the_error_of_each_side_is_from_its_own_growth() {
    let capital = 1.0;
    let benchmark: Vec<f64> = (0..8).map(|bar| 3.0 * 4.0_f64.powi(bar)).collect();
    for (epsilons, is_real) in [(36.0, false), (52.0, true)] {
        let mut primary = vec![1.0e-18; 8];
        primary[3] = epsilons * f64::EPSILON;
        let (error, _) = error_and_ratio(Some(capital), &primary, &benchmark);
        assert_eq!(error.unwrap() > 0.0, is_real, "{epsilons}");
    }
}

/// What was there before a reset neither ends a still excess nor gives a bar a
/// larger error.
#[test]
fn a_reset_forgets_the_growths_and_the_errors() {
    let capital = 1.0e9;
    let benchmark = vec![0.0; 40];
    let answer = |error: &mut TrackingError, primary: &[f64]| {
        error
            .from_pnl(primary, &benchmark[..primary.len()], capital, capital)
            .unwrap();
        error.value().unwrap()
    };
    // A growth of 0.1% on each bar, and `more` of the capital on one.
    let growth = |more: f64| -> Vec<f64> {
        let mut level = capital;
        let mut next = |bar| {
            let pnl = level * (0.001 + if bar == 20 { more } else { 0.0 });
            level += pnl;
            pnl
        };
        (0..40).map(&mut next).collect()
    };
    for (more, is_real) in [(0.0, false), (1.0e-13, true)] {
        let mut new = TrackingError::new(1.0, false, NanPolicy::Omit).unwrap();
        let mut old = new.clone();
        let wanted = answer(&mut new, &growth(more));
        assert_eq!(wanted > 0.0, is_real);
        // An excess of 1, and a capital that falls to a part of 1e-9.
        answer(&mut old, &[1.0e9, -1_999_999_998.0, 0.5, 0.5]);
        old.reset();
        assert_eq!(answer(&mut old, &growth(more)), wanted);
        assert_eq!(format!("{old:?}"), format!("{new:?}"));
    }
}

/// Two still bars are at most twice their error apart: 16 epsilon for equity.
#[test]
fn a_move_beyond_the_errors_of_two_pairs_is_real() {
    let levels = |epsilons: f64| -> Vec<f64> {
        let level = |bar| {
            if bar > 25 {
                1.0 + epsilons * f64::EPSILON
            } else {
                1.0
            }
        };
        (0..=50).map(level).collect()
    };
    for (epsilons, is_real) in [(15.0, false), (18.0, true)] {
        let (error, ratio) = error_and_ratio(None, &levels(epsilons), &levels(0.0));
        assert_eq!(error.unwrap() > 0.0, is_real, "{epsilons}");
        assert_eq!(ratio.is_some(), is_real, "{epsilons}");
    }
}

/// How a test feeds a metric: the capital of a P&L, or none for an equity, the
/// values that select the input, and those to append.
type Fed<'a> = (Option<f64>, [&'a [f64]; 2], [&'a [f64]; 2]);

/// Two sides that fall by 2% and by 1% on each bar, once as they are and once
/// with a real move on a late bar. The first bar selects the input.
///
/// By then the capital is a small part of the sum of its levels. So the move of
/// the equity is below the error that a P&L has there, and that of the P&L is
/// above it.
fn check_what_is_appended(is_real: impl Fn(Fed) -> bool) {
    let capital = 1.0e9;
    let side = |growth: f64, more: f64| {
        let (mut levels, mut pnl) = (vec![capital], Vec::new());
        for bar in 0..250 {
            let more = if bar == 240 { more } else { 0.0 };
            pnl.push(levels[bar] * (growth + more));
            levels.push(levels[bar] + pnl[bar]);
        }
        (levels, pnl)
    };
    let (benchmark, benchmark_pnl) = side(-0.01, 0.0);
    for (epsilons, of_pnl) in [(0.0, false), (0.0, true), (40.0, false), (400.0, true)] {
        let (primary, primary_pnl) = side(-0.02, epsilons * f64::EPSILON);
        let mut inputs = Vec::new();
        if of_pnl {
            // With digits of its own, and as the difference of two levels.
            inputs.push((Some(capital), primary_pnl, benchmark_pnl.clone()));
            inputs.push((Some(capital), steps_of(&primary), steps_of(&benchmark)));
        } else {
            inputs.push((None, primary, benchmark.clone()));
        }
        for (capital, primary, benchmark) in &inputs {
            let first = if of_pnl { 1 } else { 2 };
            let (primary, benchmark) = (primary.split_at(first), benchmark.split_at(first));
            let fed = (*capital, [primary.0, benchmark.0], [primary.1, benchmark.1]);
            assert_eq!(is_real(fed), epsilons > 0.0, "{epsilons} {capital:?}");
        }
    }
}

#[test]
fn a_tracking_error_that_is_appended_has_the_error_of_its_input() {
    check_what_is_appended(|(capital, [primary, benchmark], rest)| {
        let mut metric = TrackingError::new(1.0, false, NanPolicy::Omit).unwrap();
        match capital {
            Some(capital) => metric.from_pnl(primary, benchmark, capital, capital),
            None => metric.from_equity(primary, benchmark),
        }
        .unwrap();
        for (primary, benchmark) in rest[0].iter().zip(rest[1]) {
            metric.append(*primary, *benchmark).unwrap();
        }
        metric.value().unwrap() > 0.0
    });
}

#[test]
fn an_information_ratio_that_is_appended_has_the_error_of_its_input() {
    check_what_is_appended(|(capital, [primary, benchmark], rest)| {
        let mut metric = InformationRatio::new(1.0, false, NanPolicy::Omit).unwrap();
        match capital {
            Some(capital) => metric.from_pnl(primary, benchmark, capital, capital),
            None => metric.from_equity(primary, benchmark),
        }
        .unwrap();
        for (primary, benchmark) in rest[0].iter().zip(rest[1]) {
            metric.append(*primary, *benchmark).unwrap();
        }
        metric.value().is_some()
    });
}
