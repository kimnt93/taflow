//! R11: ratios that do not change with the scale of the equity. R15: the variance
//! ratio of a spread.

use super::cases::{near, shorter, walk};
use super::draw::rule;
use taflow::indicators::{
    EquityBasis, RollingCalmar, RollingRecoveryFactor, RollingVarianceRatio, VarianceRatioOf,
};

#[derive(Debug, Clone)]
struct Case {
    period: usize,
    /// Every equity is multiplied by it.
    scale: f64,
    equity: Vec<f64>,
}

/// The largest fall below the highest value so far, as a fraction of that value.
fn largest_fall(window: &[f64]) -> f64 {
    let fall = |bar: usize| {
        let highest = window[..=bar].iter().copied().fold(f64::MIN, f64::max);
        1.0 - window[bar] / highest
    };
    (0..window.len()).map(fall).fold(0.0, f64::max)
}

fn recovery(window: &[f64]) -> Option<f64> {
    let is_finite = window.iter().all(|value| value.is_finite());
    if !is_finite || window[0] <= 0.0 {
        return None;
    }
    let fall = largest_fall(window);
    let gain = window[window.len() - 1] / window[0] - 1.0;
    Some(if fall == 0.0 { 0.0 } else { gain / fall })
}

fn calmar(window: &[f64]) -> Option<f64> {
    let is_finite = window.iter().all(|value| value.is_finite());
    let bases = &window[..window.len() - 1];
    if !is_finite || window[0] <= 0.0 || bases.iter().any(|&base| base <= 0.0) {
        return None;
    }
    let fall = largest_fall(window);
    let returns = window.windows(2).map(|step| step[1] / step[0] - 1.0);
    let mean = returns.sum::<f64>() / bases.len() as f64;
    Some(if fall == 0.0 { 0.0 } else { mean / fall })
}

fn has_no_scale(case: &Case) -> Result<(), String> {
    let Case { period, scale, .. } = *case;
    let new_calmar = || {
        RollingCalmar::new(period)
            .unwrap()
            .with_basis(EquityBasis::Fraction)
    };
    let new_recovery = || {
        RollingRecoveryFactor::new(period)
            .unwrap()
            .with_basis(EquityBasis::Fraction)
    };
    let (mut calmars, mut scaled_calmars) = (new_calmar(), new_calmar());
    let (mut factors, mut scaled_factors) = (new_recovery(), new_recovery());
    for (bar, &equity) in case.equity.iter().enumerate() {
        let window = (bar + 1)
            .checked_sub(period)
            .map(|start| &case.equity[start..=bar]);
        let answers = [
            (
                "calmar",
                calmars.append(equity),
                scaled_calmars.append(equity * scale),
                window.and_then(calmar),
            ),
            (
                "recovery",
                factors.append(equity),
                scaled_factors.append(equity * scale),
                window.and_then(recovery),
            ),
        ];
        for (name, got, scaled, wanted) in answers {
            // A fall is at least a tick of 1/5000, so it divides an error by that.
            if !near(got, wanted, 1e-11) {
                return Err(format!(
                    "bar {bar}, {name}: expected {wanted:?}, got {got:?}"
                ));
            }
            let is_power_of_two = scale.log2().fract() == 0.0;
            let is_same = if is_power_of_two {
                got.map(f64::to_bits) == scaled.map(f64::to_bits)
            } else {
                near(scaled, got, 1e-11)
            };
            if !is_same {
                return Err(format!(
                    "bar {bar}, {name}: {got:?}, and {scaled:?} for {scale} times the equity"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn taf08_r11_the_scale_of_the_equity_changes_nothing() {
    let last = |scale: f64| {
        let mut state = RollingRecoveryFactor::new(4)
            .unwrap()
            .with_basis(EquityBasis::Fraction);
        [100.0, 110.0, 99.0, 120.0].map(|equity| state.append(equity * scale))[3]
    };
    assert_eq!(last(1.0), Some(2.0), "TAF08-R11");
    assert_eq!(last(2.0), Some(2.0), "TAF08-R11: twice the equity");
    rule(
        "TAF08-R11",
        |draw, _| {
            let count = draw.within(0, 40);
            let mut equity: Vec<f64> = walk(draw, count, 30)
                .into_iter()
                .map(|ticks| (ticks.abs() + 200) as f64 / 8.0)
                .collect();
            for value in &mut equity {
                if draw.one_in(40) {
                    *value = draw.of(&[0.0, -20.0, f64::NAN, f64::INFINITY]);
                }
            }
            Case {
                period: draw.within(1, 9),
                scale: draw.of(&[2.0, 0.125, 1_048_576.0, 3.0, 0.1, 1e6]),
                equity,
            }
        },
        |case| {
            let with = |equity| Case {
                equity,
                ..case.clone()
            };
            shorter(&case.equity).into_iter().map(with).collect()
        },
        has_no_scale,
    );
}

#[derive(Debug, Clone)]
struct Pairs {
    period: usize,
    q: usize,
    /// Ticks in a price of 1.
    ticks: i64,
    pairs: Vec<(i64, i64)>,
}

/// The ratio in whole numbers: both variances are multiplied by the square of the
/// number of changes.
fn ratio(window: &[(i64, i64)], q: usize) -> f64 {
    let spread: Vec<i128> = window.iter().map(|&(a, b)| i128::from(a - b)).collect();
    let steps = spread.len() - 1;
    let total = spread[steps] - spread[0];
    let squares = |bars: usize| -> i128 {
        let changes = spread.windows(bars + 1).map(|part| part[bars] - part[0]);
        changes
            .map(|change| (change * steps as i128 - total * bars as i128).pow(2))
            .sum()
    };
    if squares(1) == 0 {
        return 1.0;
    }
    let mean = |bars: usize| squares(bars) as f64 / (steps + 1 - bars) as f64;
    mean(q) / (q as f64 * mean(1))
}

fn compares_two_horizons(case: &Pairs) -> Result<(), String> {
    let mut state = RollingVarianceRatio::new(case.period, case.q)
        .and_then(|state| state.with_ratio_of(VarianceRatioOf::Horizons))
        .unwrap();
    for (bar, &(a, b)) in case.pairs.iter().enumerate() {
        let got = state.append(a as f64 / case.ticks as f64, b as f64 / case.ticks as f64);
        let wanted = (bar + 1)
            .checked_sub(case.period)
            .map(|start| ratio(&case.pairs[start..=bar], case.q));
        if !near(got, wanted, 1e-9) {
            return Err(format!("bar {bar}: expected {wanted:?}, got {got:?}"));
        }
    }
    Ok(())
}

#[test]
fn taf08_r15_the_variance_ratio_compares_two_horizons() {
    // A spread of 0, 1, 0, 1, 0, 1: no change over 2 bars.
    let mut state = RollingVarianceRatio::new(5, 2)
        .and_then(|state| state.with_ratio_of(VarianceRatioOf::Horizons))
        .unwrap();
    let last = (0..5)
        .map(|bar| state.append(f64::from(bar % 2), 0.0))
        .last();
    assert_eq!(last, Some(Some(0.0)), "TAF08-R15");
    for (period, q) in [(9, 1), (3, 2), (6, 5)] {
        let state = RollingVarianceRatio::new(period, q).unwrap();
        let answer = state.with_ratio_of(VarianceRatioOf::Horizons);
        assert!(answer.is_err(), "TAF08-R15: period {period}, q {q}");
    }
    // A variance that overflows is no result.
    for spread in [0.0, 1e200, 0.0, 1e200, 0.0] {
        state.append(spread, 0.0);
    }
    assert_eq!(state.value(), None, "TAF08-R15: a variance above f64");
    // Spreads of a few 1e-5 and 1e-7 between two series near 100,000 are no rounding.
    for ticks in [100_000, 10_000_000] {
        let place = 100_000 * ticks;
        let pairs = [0, 3, 1, 4, 2, 7].map(|spread| (place + spread, place));
        let mut state = RollingVarianceRatio::new(6, 2)
            .and_then(|state| state.with_ratio_of(VarianceRatioOf::Horizons))
            .unwrap();
        for (a, b) in pairs {
            state.append(a as f64 / ticks as f64, b as f64 / ticks as f64);
        }
        let (got, wanted) = (state.value(), Some(ratio(&pairs, 2)));
        assert!(
            near(got, wanted, 1e-2),
            "TAF08-R15: {got:?}, not {wanted:?}"
        );
    }
    rule(
        "TAF08-R15",
        |draw, _| {
            let q = draw.within(2, 5);
            let count = draw.within(0, 30);
            // Every third spread grows by the same amount on each bar.
            let growth = draw.one_in(3).then(|| draw.within(0, 4) as i64);
            let (a, b) = (walk(draw, count, 9), walk(draw, count, 9));
            let pairs =
                a.into_iter().zip(b).enumerate().map(|(bar, (a, b))| {
                    (growth.map_or(a + 500, |growth| b + growth * bar as i64), b)
                });
            Pairs {
                period: q + 2 + draw.within(0, 6),
                q,
                ticks: draw.of(&[1, 10, 100]),
                pairs: pairs.collect(),
            }
        },
        |case| {
            let with = |pairs| Pairs {
                pairs,
                ..case.clone()
            };
            shorter(&case.pairs).into_iter().map(with).collect()
        },
        compares_two_horizons,
    );
}
