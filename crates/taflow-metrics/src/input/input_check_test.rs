use super::{InputCheck, InputGate, MetricInputKind};
use crate::{
    metrics::{Exposure, PayoffRatio, TotalReturn},
    MetricPipeline, NanPolicy,
};

const PNL: MetricInputKind = MetricInputKind::PeriodPnl {
    initial_capital: 100.0,
};

fn total_return() -> TotalReturn {
    TotalReturn::new(NanPolicy::Omit).unwrap()
}

#[test]
fn metrics_that_differ_in_what_they_were_fed_are_each_asked() {
    let mut rich = total_return();
    rich.from_pnl(&[900.0], 100.0).unwrap();
    let mut poor = total_return();
    poor.from_pnl(&[], 100.0).unwrap();
    let gates = || [rich.gate(), poor.gate()];
    assert!(InputGate::check_all(gates(), None, &[-50.0]).is_ok());
    assert!(InputGate::check_all(gates(), None, &[-500.0]).is_err());
    assert!(InputGate::check_all(gates(), Some(PNL), &[-500.0]).is_err());

    let mut high = total_return();
    high.from_equity(&[1.0]).unwrap();
    let mut low = total_return();
    low.from_equity(&[1.0e-300]).unwrap();
    let gates = || [high.gate(), low.gate()];
    assert!(InputGate::check_all(gates(), None, &[1.0e-290]).is_ok());
    assert!(InputGate::check_all(gates(), None, &[1.0e300]).is_err());
}

#[test]
fn a_pipeline_asks_metrics_with_another_capital_too() {
    let mut rich = total_return();
    rich.from_pnl(&[900.0], 100.0).unwrap();
    let mut pipeline = MetricPipeline::new();
    pipeline.add("rich", rich).unwrap();
    pipeline.add("poor", total_return()).unwrap();
    let before = format!("{:?}", pipeline.compute());
    assert!(pipeline.from_pnl(&[-500.0], 100.0).is_err());
    assert_eq!(format!("{:?}", pipeline.compute()), before);
}

#[test]
fn exposure_is_asked_about_one_value() {
    let mut exposure = Exposure::new(NanPolicy::Raise).unwrap();
    assert!(exposure.check_value(0.1).is_err());
    exposure.from_returns(&[0.1, 0.0]).unwrap();
    assert!(exposure.check_value(0.1).is_ok());
    for refused in [-2.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            exposure.check_value(refused).unwrap_err(),
            exposure.clone().append(refused).unwrap_err()
        );
    }
    assert_eq!(exposure.len(), 2);
}

#[test]
fn an_empty_slice_needs_no_domain_where_it_needed_none() {
    let mut ratio = PayoffRatio::new(NanPolicy::Omit).unwrap();
    assert_eq!(ratio.extend(&[]), Ok(None));
    assert!(ratio.extend(&[1.0]).is_err());
    assert!(total_return().extend(&[]).is_err());
}
