use super::{MetricInputKind, MetricInputState, NanPolicy};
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
