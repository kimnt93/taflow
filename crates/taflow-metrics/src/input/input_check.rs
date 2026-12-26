use super::{MetricInputKind, MetricInputState};
use crate::{metrics::*, MetricResult};

/// Asks a metric before it is fed, so that several metrics can take an input
/// together or not at all.
///
/// Not part of the public interface: it is here for `MetricPipeline` and for
/// the one of the Python package, which is another crate.
#[doc(hidden)]
pub trait InputCheck {
    /// Return the error of `extend` with these values or, with a `kind`, of the
    /// `from_*` method of that kind, without a change of the metric.
    fn check_input(&self, kind: Option<MetricInputKind>, values: &[f64]) -> MetricResult<()>;
}

impl InputCheck for MetricInputState {
    fn check_input(&self, kind: Option<MetricInputKind>, values: &[f64]) -> MetricResult<()> {
        let Some(kind) = kind else {
            return self.check(values);
        };
        let mut selected = self.clone();
        selected.bind(kind)?;
        selected.check(values)
    }
}

impl InputCheck for Exposure {
    fn check_input(&self, kind: Option<MetricInputKind>, values: &[f64]) -> MetricResult<()> {
        // The state has a fixed size, so a trial on a copy is cheap.
        let mut trial = self.clone();
        match kind {
            Some(_) => trial.from_returns(values).map(|_| ()),
            None => trial.extend(values).map(|_| ()),
        }
    }
}

macro_rules! ask_the_input {
    ($($metric:ident),+ $(,)?) => {
        $(impl InputCheck for $metric {
            fn check_input(
                &self,
                kind: Option<MetricInputKind>,
                values: &[f64],
            ) -> MetricResult<()> {
                self.input.check_input(kind, values)
            }
        })+
    };
}

ask_the_input!(
    AnnualizedReturn,
    AnnualizedVolatility,
    AverageDrawdown,
    AverageLoss,
    AverageWin,
    BreakevenRate,
    CalmarRatio,
    CommonSenseRatio,
    CompositeProfitabilityConsistencyIndex,
    ConditionalDrawdownAtRisk,
    DeflatedSharpeRatio,
    DownsideDeviation,
    EntropicValueAtRisk,
    GainToPainRatio,
    HistoricalExpectedShortfall,
    HistoricalValueAtRisk,
    KellyCriterion,
    LongestLosingStreak,
    LongestWinningStreak,
    MaximumDrawdown,
    MaximumDrawdownDuration,
    ModifiedSharpeRatio,
    OmegaRatio,
    PainIndex,
    PainRatio,
    ParametricExpectedShortfall,
    ParametricValueAtRisk,
    PayoffRatio,
    ProbabilisticSharpeRatio,
    ProfitFactor,
    RecoveryFactor,
    SharpeRatio,
    SortinoRatio,
    StabilityOfTimeSeries,
    TailRatio,
    TotalReturn,
    UlcerIndex,
    UlcerPerformanceIndex,
    WinRate,
);
