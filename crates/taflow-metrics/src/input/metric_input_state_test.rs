use super::{MetricInputKind, MetricInputState, NanPolicy};
use crate::metrics::{AnnualizedVolatility, SharpeRatio};
use approx::assert_relative_eq;

#[test]
fn converts_every_supported_domain_and_tracks_usable_length() {
    let returns = [0.02, -0.02, 0.05];
    let equity = [100.0, 102.0, 99.96, 104.958];
    let pnl = [2.0, -2.04, 4.998];
    let logs = returns.map(f64::ln_1p);

    let mut observed = Vec::new();
    for (kind, values) in [
        (MetricInputKind::Returns, returns.as_slice()),
        (MetricInputKind::LogReturns, logs.as_slice()),
        (MetricInputKind::Equity, equity.as_slice()),
        (
            MetricInputKind::PeriodPnl {
                initial_capital: 100.0,
            },
            pnl.as_slice(),
        ),
    ] {
        let mut state = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        let converted: Vec<_> = values
            .iter()
            .filter_map(|&value| state.append(value).unwrap())
            .collect();
        assert_eq!(state.len(), 3);
        observed.push(converted);
    }
    for converted in observed {
        for (actual, expected) in converted.iter().zip(returns) {
            assert_relative_eq!(*actual, expected, epsilon = 1e-14);
        }
    }

    for kind in [MetricInputKind::RawPnl, MetricInputKind::Trades] {
        let mut state = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        assert_eq!(state.append(7.5).unwrap(), Some(7.5));
    }
}

#[test]
fn omission_and_reset_preserve_converter_semantics() {
    let mut state = MetricInputState::new(MetricInputKind::Equity, NanPolicy::Omit).unwrap();
    assert_eq!(state.append(100.0).unwrap(), None);
    assert_eq!(state.append(f64::NAN).unwrap(), None);
    assert_relative_eq!(state.append(110.0).unwrap().unwrap(), 0.1);
    assert_eq!(state.len(), 1);
    state.reset();
    assert!(state.is_empty());
    assert_eq!(state.append(100.0).unwrap(), None);
    assert_relative_eq!(state.append(110.0).unwrap().unwrap(), 0.1);
}

#[test]
fn failures_do_not_mutate_conversion_state() {
    let mut equity = MetricInputState::new(MetricInputKind::Equity, NanPolicy::Raise).unwrap();
    assert_eq!(equity.append(100.0).unwrap(), None);
    assert!(equity.append(f64::NAN).is_err());
    assert_relative_eq!(equity.append(110.0).unwrap().unwrap(), 0.1);

    let mut pnl = MetricInputState::new(
        MetricInputKind::PeriodPnl {
            initial_capital: 100.0,
        },
        NanPolicy::Omit,
    )
    .unwrap();
    assert!(pnl.append(-101.0).is_err());
    assert_eq!(pnl.append(10.0).unwrap(), Some(0.1));
    assert_eq!(pnl.append(-110.0).unwrap(), Some(-1.0));
    assert!(pnl.append(0.0).is_err());
}

#[test]
fn validates_configuration_and_nonfinite_values() {
    assert!(MetricInputState::new(
        MetricInputKind::PeriodPnl {
            initial_capital: 0.0,
        },
        NanPolicy::Omit,
    )
    .is_err());
    assert!(NanPolicy::try_from("propagate").is_err());
    let mut state = MetricInputState::new(MetricInputKind::Returns, NanPolicy::Omit).unwrap();
    assert!(state.append(f64::INFINITY).is_err());
    assert!(state.append(-1.01).is_err());
    assert!(state.is_empty());
    assert_eq!(state.append(-1.0).unwrap(), Some(-1.0));
}

#[test]
fn specialized_bulk_matches_scalar_state_and_bits() {
    let returns = [0.02, f64::NAN, -0.01, 0.0, 0.04];
    for kind in [
        MetricInputKind::Returns,
        MetricInputKind::LogReturns,
        MetricInputKind::RawPnl,
        MetricInputKind::Trades,
    ] {
        let input = if kind == MetricInputKind::LogReturns {
            returns.map(|value| if value.is_nan() { value } else { value.ln_1p() })
        } else {
            returns
        };
        let mut scalar = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        let scalar_values: Vec<_> = input
            .iter()
            .filter_map(|&value| scalar.append(value).unwrap())
            .collect();
        let mut bulk = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        let mut bulk_values = Vec::new();
        bulk.extend(&input, |value| {
            bulk_values.push(value);
            Ok(())
        })
        .unwrap();
        assert_eq!(bulk_values, scalar_values);
        assert_eq!(bulk.len(), scalar.len());
    }

    for (kind, input) in [
        (
            MetricInputKind::Equity,
            vec![100.0, 102.0, f64::NAN, 101.0, 105.0],
        ),
        (
            MetricInputKind::PeriodPnl {
                initial_capital: 100.0,
            },
            vec![2.0, -1.0, f64::NAN, 4.0, -3.0],
        ),
    ] {
        let mut scalar = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        let scalar_values: Vec<_> = input
            .iter()
            .filter_map(|&value| scalar.append(value).unwrap())
            .collect();
        let mut bulk = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        let mut bulk_values = Vec::new();
        bulk.extend(&input, |value| {
            bulk_values.push(value);
            Ok(())
        })
        .unwrap();
        assert_eq!(bulk_values, scalar_values);
        assert_eq!(bulk.len(), scalar.len());
    }
}

#[test]
fn a_refused_slice_gives_nothing_to_the_consumer() {
    let mut state = MetricInputState::new(MetricInputKind::Equity, NanPolicy::Omit).unwrap();
    let mut consumed = Vec::new();
    let mut feed = |state: &mut MetricInputState, levels: &[f64]| {
        state.extend(levels, |simple_return| {
            consumed.push(simple_return);
            Ok(())
        })
    };
    feed(&mut state, &[100.0, 150.0]).unwrap();
    let error = feed(&mut state, &[300.0, f64::NAN, 0.0]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid equity observation at position 4: 0 (equity must be greater than zero)"
    );
    assert_eq!(state.len(), 1);
    // The next return is from the last level that was taken.
    feed(&mut state, &[75.0]).unwrap();
    assert_eq!(consumed, [0.5, -0.5]);
}

#[test]
fn only_converted_returns_have_a_rounding() {
    let of = |kind| {
        MetricInputState::new(kind, NanPolicy::Omit)
            .unwrap()
            .rounding(1.01, 0.01)
    };
    for kind in [MetricInputKind::Returns, MetricInputKind::LogReturns] {
        assert_eq!(of(kind), 0.0);
    }
    let equity = of(MetricInputKind::Equity) / f64::EPSILON;
    assert!((4.0..5.0).contains(&equity), "{equity}");
    // Relative to the return: the P&L was never part of a level.
    let initial_capital = 100.0;
    let pnl = of(MetricInputKind::PeriodPnl { initial_capital }) / f64::EPSILON;
    assert!((0.01..0.1).contains(&pnl), "{pnl}");
}

#[test]
fn a_bound_or_reset_converter_is_as_a_new_one() {
    let initial_capital = 100.0;
    for (kind, values) in [
        (MetricInputKind::Equity, [100.0, 101.0, 99.0]),
        (
            MetricInputKind::PeriodPnl { initial_capital },
            [1.0e-9, 1.0, -2.0],
        ),
    ] {
        let new = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        let mut state = MetricInputState::unbound(NanPolicy::Omit);
        state.bind(kind).unwrap();
        assert_eq!(format!("{state:?}"), format!("{new:?}"));
        state.extend(&values, |_| Ok(())).unwrap();
        state.reset();
        assert_eq!(format!("{state:?}"), format!("{new:?}"));
    }
}

#[test]
fn a_slice_whose_ratio_overflows_is_refused_whole() {
    let small = MetricInputKind::PeriodPnl {
        initial_capital: 1.0e-300,
    };
    for (kind, values) in [
        (MetricInputKind::Equity, [1.0, 1.0e-300, 1.0e300]),
        (small, [0.0, 0.0, 1.0e300]),
    ] {
        let mut state = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        let refused = state.extend(&values, |_| Ok(()));
        assert!(refused.unwrap_err().to_string().contains("position 2"));
        assert!(state.is_empty());
    }
}

/// The answers of one period a year, in the order in which they are asked for.
fn ratio_and_volatility(kind: MetricInputKind, values: &[f64]) -> (Option<f64>, Option<f64>) {
    let mut ratio = SharpeRatio::new(1.0, 0.0, NanPolicy::Omit).unwrap();
    let mut volatility = AnnualizedVolatility::new(1.0, NanPolicy::Omit).unwrap();
    ratio.input.bind(kind).unwrap();
    volatility.input.bind(kind).unwrap();
    (
        ratio.extend(values).unwrap(),
        volatility.extend(values).unwrap(),
    )
}

/// `n` bars that stand still but for one move of `size` have a deviation of
/// `size / sqrt(n)` and a ratio of `1 / sqrt(n)`.
#[test]
fn a_move_on_one_bar_of_a_still_series_is_no_rounding() {
    let still = |bars: usize, level: f64, step: f64| -> Vec<f64> {
        let moved = |bar| if bar > bars / 2 { level + step } else { level };
        (0..=bars).map(moved).collect()
    };
    let once = |bars: usize| -> Vec<f64> { (0..bars).map(|bar| f64::from(bar == 7)).collect() };
    let pnl = |initial_capital| MetricInputKind::PeriodPnl { initial_capital };
    for (kind, values, bars, size) in [
        (
            MetricInputKind::Equity,
            still(252, 1.0e12, 0.01),
            252,
            1.0e-14,
        ),
        (
            MetricInputKind::Equity,
            still(2_500, 2.5e13, 1.0),
            2_500,
            4.0e-14,
        ),
        (pnl(2.5e13), once(2_500), 2_500, 4.0e-14),
    ] {
        let root = f64::from(bars).sqrt();
        let (ratio, volatility) = ratio_and_volatility(kind, &values);
        assert_relative_eq!(ratio.unwrap(), 1.0 / root, max_relative = 1.0e-9);
        // The last place of the level is a hundredth of the move.
        assert_relative_eq!(volatility.unwrap(), size / root, max_relative = 0.02);
    }
}

#[test]
fn what_only_rounding_moves_has_no_ratio() {
    let initial_capital = 1.0e9;
    let growth = (0..=250).map(|bar| 100.0 * 1.01_f64.powi(bar)).collect();
    for (kind, values) in [
        // The example of the decision on the issue.
        (
            MetricInputKind::PeriodPnl { initial_capital },
            vec![1.0; 250],
        ),
        (MetricInputKind::Equity, growth),
    ] {
        assert_eq!(ratio_and_volatility(kind, &values), (None, Some(0.0)));
    }
}

/// The still bars, the move and the end of the range, whichever way they come.
#[test]
fn the_range_of_the_returns_is_kept_in_step() {
    let initial_capital = 2.5e13;
    let mut levels = vec![2.5e13; 40];
    levels[20..].fill(2.5e13 + 1.0);
    for (kind, values) in [
        (MetricInputKind::Equity, levels),
        (
            MetricInputKind::PeriodPnl { initial_capital },
            (0..40).map(|bar| f64::from(bar % 13 == 5)).collect(),
        ),
    ] {
        let mut whole = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        whole.extend(&values, |_| Ok(())).unwrap();
        let wanted = format!("{whole:?}");
        let mut single = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        for &value in &values {
            single.append(value).unwrap();
        }
        assert_eq!(format!("{single:?}"), wanted);
        for cut in 0..=values.len() {
            let mut state = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
            state.extend(&values[..cut], |_| Ok(())).unwrap();
            let before = format!("{state:?}");
            for refused in [vec![1.0e13, f64::INFINITY], vec![-9.0e99]] {
                assert!(state.extend(&refused, |_| Ok(())).is_err());
                assert!(state.append(refused[refused.len() - 1]).is_err());
            }
            assert_eq!(format!("{state:?}"), before);
            // The same domain once more goes on with the same series.
            state.bind(kind).unwrap();
            state.extend(&values[cut..], |_| Ok(())).unwrap();
            assert_eq!(format!("{state:?}"), wanted);
        }
    }
}

/// A slice is tested as a whole first. Each of these passes that quick test when
/// one limit of it is wider, and `append` refuses its last value.
#[test]
fn a_whole_slice_is_refused_where_one_by_one_is() {
    let pnl = |initial_capital| MetricInputKind::PeriodPnl { initial_capital };
    // Adding in blocks leaves 4 epsilon of the capital, one by one only 2: then
    // 2.4 more are too much.
    let mut collapse = vec![-(0.0625 - f64::EPSILON / 4.0); 16];
    collapse.extend([-0.15 * f64::EPSILON; 16]);
    let mut sixteenths = vec![-6.25; 16];
    sixteenths[15] = -6.250000000000002;
    for (limit, kind, before, values) in [
        (
            "the largest log return",
            MetricInputKind::LogReturns,
            0.5,
            vec![709.0, 709.782_712_893_384_1],
        ),
        (
            "the level before",
            MetricInputKind::Equity,
            1.0e-300,
            vec![1.0e150],
        ),
        ("the safe level", pnl(1.0e-155), 0.0, vec![1.0e160]),
        ("the margin of a block", pnl(1.0), 0.0, collapse),
        ("the bars of a block", pnl(100.0), 0.0, sixteenths),
    ] {
        let mut whole = MetricInputState::new(kind, NanPolicy::Omit).unwrap();
        whole.append(before).unwrap();
        let mut single = whole.clone();
        let refused = values
            .iter()
            .try_for_each(|&value| single.append(value).map(|_| ()))
            .expect_err(limit);
        let unchanged = format!("{whole:?}");
        assert_eq!(whole.extend(&values, |_| Ok(())), Err(refused), "{limit}");
        assert_eq!(format!("{whole:?}"), unchanged, "{limit}");
    }
}
