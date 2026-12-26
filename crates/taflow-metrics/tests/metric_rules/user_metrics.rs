//! Metrics that a user wrote with the exported macros, as the metrics of the
//! crate were written before they checked an input first.

use taflow_metrics::{
    impl_return_metric_lifecycle, MetricError, MetricInputState, MetricResult, NanPolicy,
};

/// It feeds itself one by one, so a refused input leaves the observations before
/// the bad value.
struct MeanOfAUser {
    input: MetricInputState,
    sum: f64,
}

impl MeanOfAUser {
    fn new() -> Self {
        Self {
            input: MetricInputState::unbound(NanPolicy::Omit),
            sum: 0.0,
        }
    }

    fn extend(&mut self, values: &[f64]) -> MetricResult<Option<f64>> {
        for &value in values {
            if let Some(observation) = self.input.append(value)? {
                self.sum += observation;
            }
        }
        Ok(self.value())
    }

    fn value(&self) -> Option<f64> {
        (!self.input.is_empty()).then(|| self.sum / self.input.len() as f64)
    }
}

impl_return_metric_lifecycle!(MeanOfAUser);

type Feed = fn(&mut MeanOfAUser, &[f64]) -> MetricResult<()>;

#[test]
fn a_metric_that_feeds_itself_keeps_its_count_with_its_sum() {
    // Each input is two returns and a bad value, then one more return.
    let cases: [(Feed, [f64; 4], [f64; 2]); 4] = [
        (
            |mean, values| mean.from_returns(values).map(|_| ()),
            [f64::NAN, 0.25, 0.5, f64::INFINITY],
            [f64::NAN, 0.75],
        ),
        (
            |mean, values| mean.from_log_returns(values).map(|_| ()),
            [f64::NAN, 1.25_f64.ln(), 1.5_f64.ln(), f64::INFINITY],
            [f64::NAN, 1.75_f64.ln()],
        ),
        (
            |mean, values| mean.from_equity(values).map(|_| ()),
            [64.0, 80.0, 120.0, 0.0],
            [f64::NAN, 210.0],
        ),
        (
            |mean, values| mean.from_pnl(values, 64.0).map(|_| ()),
            [f64::NAN, 16.0, 40.0, -900.0],
            [f64::NAN, 90.0],
        ),
    ];
    for (from, refused, more) in cases {
        let mut mean = MeanOfAUser::new();
        assert!(from(&mut mean, &refused).is_err());
        assert_eq!(mean.input.len(), 2, "after {refused:?}");
        from(&mut mean, &more).unwrap();
        let value = mean.value().unwrap();
        assert!((value - 0.5).abs() < 1.0e-15, "{value} after {refused:?}");
    }
    // It took a first level, but no observation: the domain is still open.
    let mut mean = MeanOfAUser::new();
    assert!(mean.from_equity(&[100.0, 0.0]).is_err());
    mean.from_returns(&[0.5]).unwrap();
    assert_eq!(mean.value(), Some(0.5));
}

/// The error of a user, which tells as an error of the crate what it is.
struct TooLong(usize);

impl std::convert::From<TooLong> for MetricError {
    fn from(error: TooLong) -> Self {
        Self::InvalidParameter {
            name: "values",
            value: error.0.to_string(),
            reason: "two at a time",
        }
    }
}

struct PairOfAUser {
    input: MetricInputState,
}

impl PairOfAUser {
    fn extend(&mut self, values: &[f64]) -> Result<(), TooLong> {
        if values.len() > 2 {
            return Err(TooLong(values.len()));
        }
        Ok(())
    }
}

impl_return_metric_lifecycle!(PairOfAUser);

#[test]
fn a_metric_may_have_an_error_of_its_own() {
    let mut pair = PairOfAUser {
        input: MetricInputState::unbound(NanPolicy::Omit),
    };
    for refused in [
        pair.from_returns(&[0.5; 3]).err(),
        pair.from_log_returns(&[0.5; 3]).err(),
        pair.from_pnl(&[0.5; 3], 100.0).err(),
        pair.from_equity(&[0.5; 3]).err(),
    ] {
        let text = refused.unwrap().to_string();
        assert!(text.contains("two at a time"), "{text}");
    }
    pair.from_returns(&[0.5; 2]).unwrap();
}
