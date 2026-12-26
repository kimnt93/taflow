use super::{MetricInputKind, MetricInputState};
use crate::{metrics::*, MetricResult};

/// Asks a metric before it is fed, so that several metrics can take an input
/// together or not at all.
///
/// Not part of the public interface: it is here for `MetricPipeline` and for
/// the one of the Python package, which is another crate.
#[doc(hidden)]
pub trait InputCheck {
    /// Return the error of `append` with this value, without a change.
    fn check_value(&self, value: f64) -> MetricResult<()>;

    /// Copy what decides which input the metric takes. It has a fixed size.
    fn gate(&self) -> InputGate;
}

/// Decides, apart from its metric, which input that metric takes.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct InputGate(Gate);

#[derive(Debug, Clone)]
enum Gate {
    Converter(MetricInputState),
    Exposure(Exposure),
}

impl InputGate {
    /// Return the error of `extend` with these values or, with a `kind`, of the
    /// `from_*` method of that kind.
    pub fn check(&self, kind: Option<MetricInputKind>, values: &[f64]) -> MetricResult<()> {
        match (self.0.clone(), kind) {
            (Gate::Converter(converter), None) => converter.check(values),
            (Gate::Converter(mut converter), Some(kind)) => {
                converter.bind(kind)?;
                converter.check(values)
            }
            (Gate::Exposure(mut exposure), None) => exposure.extend(values).map(|_| ()),
            (Gate::Exposure(mut exposure), Some(_)) => exposure.from_returns(values).map(|_| ()),
        }
    }

    /// Return the error of the first gate that refuses the values.
    ///
    /// The metrics of a pipeline mostly have equal converters, and an input
    /// that one of these takes is not checked for the next.
    pub fn check_all(
        gates: impl IntoIterator<Item = Self>,
        kind: Option<MetricInputKind>,
        values: &[f64],
    ) -> MetricResult<()> {
        let mut last: Option<Self> = None;
        for gate in gates {
            if last.as_ref().is_some_and(|last| last.takes_the_same(&gate)) {
                continue;
            }
            gate.check(kind, values)?;
            last = Some(gate);
        }
        Ok(())
    }

    /// Whether an input that one of the gates takes is taken by all.
    pub(crate) fn all_take_the_same(gates: impl IntoIterator<Item = Self>) -> bool {
        let mut gates = gates.into_iter();
        let first = gates.next();
        first.is_none_or(|first| gates.all(|gate| first.takes_the_same(&gate)))
    }

    fn takes_the_same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Gate::Converter(one), Gate::Converter(other)) => one.takes_the_same(other),
            _ => false,
        }
    }
}

impl InputCheck for Exposure {
    fn check_value(&self, value: f64) -> MetricResult<()> {
        self.clone().append(value).map(|_| ())
    }

    fn gate(&self) -> InputGate {
        InputGate(Gate::Exposure(self.clone()))
    }
}

macro_rules! ask_the_input {
    ($($metric:ident),+ $(,)?) => {
        $(impl InputCheck for $metric {
            fn check_value(&self, value: f64) -> MetricResult<()> {
                self.input.check_value(value)
            }

            fn gate(&self) -> InputGate {
                InputGate(Gate::Converter(self.input.clone()))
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
