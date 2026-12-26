use std::any::Any;

use crate::{
    input::{InputCheck, InputGate},
    metrics::{
        AnnualizedReturn, AnnualizedVolatility, AverageDrawdown, CalmarRatio,
        ConditionalDrawdownAtRisk, DeflatedSharpeRatio, DownsideDeviation, EntropicValueAtRisk,
        GainToPainRatio, HistoricalExpectedShortfall, HistoricalValueAtRisk, MaximumDrawdown,
        ModifiedSharpeRatio, OmegaRatio, PainIndex, PainRatio, ParametricExpectedShortfall,
        ParametricValueAtRisk, ProbabilisticSharpeRatio, RecoveryFactor, SharpeRatio, SortinoRatio,
        StabilityOfTimeSeries, TailRatio, TotalReturn, UlcerIndex, UlcerPerformanceIndex,
    },
    MetricError, MetricInputKind, MetricResult,
};

/// Semantic input domain selected for all metrics in a pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricPipelineInputKind {
    Returns,
    LogReturns,
    Equity,
    PeriodPnl,
}

/// Type-erased lifecycle used by `MetricPipeline` to own configured metrics.
#[allow(
    clippy::len_without_is_empty,
    reason = "adding `is_empty` would extend the public API"
)]
pub trait PipelineMetric: Send {
    fn supports(&self, input_kind: MetricPipelineInputKind) -> bool;
    #[allow(
        clippy::wrong_self_convention,
        reason = "the method name is public API"
    )]
    fn from_returns(&mut self, returns: &[f64]) -> MetricResult<()>;
    #[allow(
        clippy::wrong_self_convention,
        reason = "the method name is public API"
    )]
    fn from_log_returns(&mut self, log_returns: &[f64]) -> MetricResult<()>;
    #[allow(
        clippy::wrong_self_convention,
        reason = "the method name is public API"
    )]
    fn from_equity(&mut self, equity: &[f64]) -> MetricResult<()>;
    #[allow(
        clippy::wrong_self_convention,
        reason = "the method name is public API"
    )]
    fn from_pnl(&mut self, pnl: &[f64], initial_capital: f64) -> MetricResult<()>;
    fn append(&mut self, value: f64) -> MetricResult<()>;
    fn extend(&mut self, values: &[f64]) -> MetricResult<()>;
    fn compute(&mut self) -> Option<f64>;
    fn reset(&mut self);
    fn len(&self) -> usize;
}

/// A metric of this crate: it can be asked before it is fed.
trait CheckedMetric: PipelineMetric + InputCheck {}

impl<M: PipelineMetric + InputCheck> CheckedMetric for M {}

macro_rules! impl_return_pipeline_metric {
    ($($state:ty),+ $(,)?) => {
        $(impl PipelineMetric for $state {
            fn supports(&self, _: MetricPipelineInputKind) -> bool {
                true
            }
            fn from_returns(&mut self, values: &[f64]) -> MetricResult<()> {
                <$state>::from_returns(self, values).map(|_| ())
            }
            fn from_log_returns(&mut self, values: &[f64]) -> MetricResult<()> {
                <$state>::from_log_returns(self, values).map(|_| ())
            }
            fn from_equity(&mut self, values: &[f64]) -> MetricResult<()> {
                <$state>::from_equity(self, values).map(|_| ())
            }
            fn from_pnl(&mut self, values: &[f64], initial_capital: f64) -> MetricResult<()> {
                <$state>::from_pnl(self, values, initial_capital).map(|_| ())
            }
            fn append(&mut self, value: f64) -> MetricResult<()> {
                <$state>::append(self, value).map(|_| ())
            }
            fn extend(&mut self, values: &[f64]) -> MetricResult<()> {
                <$state>::extend(self, values).map(|_| ())
            }
            fn compute(&mut self) -> Option<f64> {
                <$state>::compute(self)
            }
            fn reset(&mut self) {
                <$state>::reset(self)
            }
            fn len(&self) -> usize {
                <$state>::len(self)
            }
        })+

        /// Tell the metrics of this crate from those that a user wrote.
        fn own<M: PipelineMetric + 'static>(metric: M) -> Metric {
            let mut metric = Some(metric);
            $(if let Some(found) = (&mut metric as &mut dyn Any).downcast_mut::<Option<$state>>() {
                return Metric::Checked(Box::new(found.take().expect("just filled")));
            })+
            Metric::Foreign(Box::new(metric.expect("taken only by a return")))
        }
    };
}

impl_return_pipeline_metric!(
    SharpeRatio,
    SortinoRatio,
    TotalReturn,
    AnnualizedReturn,
    AnnualizedVolatility,
    MaximumDrawdown,
    DownsideDeviation,
    CalmarRatio,
    OmegaRatio,
    GainToPainRatio,
    PainIndex,
    UlcerIndex,
    AverageDrawdown,
    ConditionalDrawdownAtRisk,
    EntropicValueAtRisk,
    HistoricalExpectedShortfall,
    HistoricalValueAtRisk,
    ParametricExpectedShortfall,
    ParametricValueAtRisk,
    RecoveryFactor,
    StabilityOfTimeSeries,
    TailRatio,
    DeflatedSharpeRatio,
    ModifiedSharpeRatio,
    PainRatio,
    ProbabilisticSharpeRatio,
    UlcerPerformanceIndex,
);

enum Metric {
    Checked(Box<dyn CheckedMetric>),
    Foreign(Box<dyn PipelineMetric>),
}

impl Metric {
    fn get(&self) -> &dyn PipelineMetric {
        match self {
            Self::Checked(metric) => metric.as_ref(),
            Self::Foreign(metric) => metric.as_ref(),
        }
    }

    fn get_mut(&mut self) -> &mut dyn PipelineMetric {
        match self {
            Self::Checked(metric) => metric.as_mut(),
            Self::Foreign(metric) => metric.as_mut(),
        }
    }
}

struct NamedMetric {
    name: String,
    metric: Metric,
}

/// Pipeline of configured metrics addressed by caller-provided names.
///
/// `append`, `extend` and the `from_*` methods ask every metric of this crate
/// before the first one is fed. When one refuses, no metric has changed, and a
/// first `from_*` call leaves the input domain open.
///
/// A [`PipelineMetric`] that you wrote cannot be asked, only fed. The pipeline
/// feeds these first, in the order in which they were added, when no metric of
/// this crate refuses. So when yours refuses, no metric of this crate has
/// changed. What yours did before it returned the error stays, and so does the
/// input that others of yours, added before it, have taken. With one such
/// metric that changes nothing when it fails, the whole pipeline does so too.
pub struct MetricPipeline {
    metrics: Vec<NamedMetric>,
    input_kind: Option<MetricPipelineInputKind>,
    /// Whether all metrics of this crate take the same input. They stay so, as
    /// only the pipeline can feed them.
    in_step: bool,
    has_foreign: bool,
}

impl Default for MetricPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl MetricPipeline {
    /// Construct an empty pipeline. Add configured metrics before ingesting data.
    pub fn new() -> Self {
        Self {
            metrics: Vec::new(),
            input_kind: None,
            in_step: false,
            has_foreign: false,
        }
    }

    /// Add a configured metric under a unique caller-provided name.
    pub fn add<M>(&mut self, name: impl Into<String>, metric: M) -> MetricResult<&mut Self>
    where
        M: PipelineMetric + 'static,
    {
        if self.input_kind.is_some() {
            return Err(MetricError::InvalidParameter {
                name: "metric",
                value: "configured metric".to_owned(),
                reason: "metrics must be added before pipeline input is selected",
            });
        }
        let name = name.into();
        if name.is_empty() || self.metrics.iter().any(|entry| entry.name == name) {
            return Err(MetricError::InvalidParameter {
                name: "name",
                value: name,
                reason: "metric name must be non-empty and unique",
            });
        }
        let metric = own(metric);
        self.has_foreign |= matches!(metric, Metric::Foreign(_));
        self.metrics.push(NamedMetric { name, metric });
        Ok(self)
    }

    pub fn from_returns(&mut self, returns: &[f64]) -> MetricResult<&mut Self> {
        self.ingest(MetricPipelineInputKind::Returns, returns, None)
    }

    pub fn from_log_returns(&mut self, values: &[f64]) -> MetricResult<&mut Self> {
        self.ingest(MetricPipelineInputKind::LogReturns, values, None)
    }

    pub fn from_equity(&mut self, values: &[f64]) -> MetricResult<&mut Self> {
        self.ingest(MetricPipelineInputKind::Equity, values, None)
    }

    pub fn from_pnl(&mut self, pnl: &[f64], initial_capital: f64) -> MetricResult<&mut Self> {
        self.ingest(
            MetricPipelineInputKind::PeriodPnl,
            pnl,
            Some(initial_capital),
        )
    }

    fn ingest(
        &mut self,
        input_kind: MetricPipelineInputKind,
        values: &[f64],
        initial_capital: Option<f64>,
    ) -> MetricResult<&mut Self> {
        self.check_domain(input_kind)?;
        let initial_capital = initial_capital.unwrap_or_default();
        let kind = match input_kind {
            MetricPipelineInputKind::Returns => MetricInputKind::Returns,
            MetricPipelineInputKind::LogReturns => MetricInputKind::LogReturns,
            MetricPipelineInputKind::Equity => MetricInputKind::Equity,
            MetricPipelineInputKind::PeriodPnl => MetricInputKind::PeriodPnl { initial_capital },
        };
        self.check_input(Some(kind), values)?;
        self.feed(|metric| match input_kind {
            MetricPipelineInputKind::Returns => metric.from_returns(values),
            MetricPipelineInputKind::LogReturns => metric.from_log_returns(values),
            MetricPipelineInputKind::Equity => metric.from_equity(values),
            MetricPipelineInputKind::PeriodPnl => metric.from_pnl(values, initial_capital),
        })?;
        self.input_kind = Some(input_kind);
        self.in_step = InputGate::all_take_the_same(self.checked().map(|metric| metric.gate()));
        Ok(self)
    }

    /// The metrics that can be asked before they are fed.
    fn checked(&self) -> impl Iterator<Item = &dyn CheckedMetric> {
        self.metrics.iter().filter_map(|entry| match &entry.metric {
            Metric::Checked(metric) => Some(metric.as_ref()),
            Metric::Foreign(_) => None,
        })
    }

    /// Return the error of the first metric of this crate that would refuse.
    fn check_input(&self, kind: Option<MetricInputKind>, values: &[f64]) -> MetricResult<()> {
        InputGate::check_all(self.checked().map(|metric| metric.gate()), kind, values)
    }

    /// Feed every metric. Those that a user wrote come first: only they can
    /// still refuse.
    fn feed(
        &mut self,
        mut take: impl FnMut(&mut dyn PipelineMetric) -> MetricResult<()>,
    ) -> MetricResult<()> {
        for foreign in [true, false] {
            if foreign && !self.has_foreign {
                continue;
            }
            for entry in &mut self.metrics {
                if matches!(entry.metric, Metric::Foreign(_)) == foreign {
                    take(entry.metric.get_mut())?;
                }
            }
        }
        Ok(())
    }

    fn check_domain(&self, input_kind: MetricPipelineInputKind) -> MetricResult<()> {
        if self
            .input_kind
            .is_some_and(|selected| selected != input_kind)
        {
            return Err(MetricError::InvalidParameter {
                name: "input_kind",
                value: format!("{input_kind:?}"),
                reason: "pipeline input domain is already selected",
            });
        }
        if let Some(entry) = self
            .metrics
            .iter()
            .find(|entry| !entry.metric.get().supports(input_kind))
        {
            return Err(MetricError::InvalidParameter {
                name: "metric",
                value: entry.name.clone(),
                reason: "metric does not support the selected pipeline input domain",
            });
        }
        Ok(())
    }

    pub fn append(&mut self, value: f64) -> MetricResult<&mut Self> {
        if self.input_kind.is_none() {
            return Err(MetricError::InvalidParameter {
                name: "input_kind",
                value: "unbound".to_owned(),
                reason: "call a semantic from_* method before append or extend",
            });
        }
        // In step, the first metric answers for all. When it is also the first
        // one fed, its own refusal comes before any metric has changed.
        let asked = match (self.in_step, self.has_foreign) {
            (false, _) => self.metrics.len(),
            (true, true) => 1,
            (true, false) => 0,
        };
        self.checked()
            .take(asked)
            .try_for_each(|metric| metric.check_value(value))?;
        self.feed(|metric| metric.append(value))?;
        Ok(self)
    }

    pub fn extend(&mut self, values: &[f64]) -> MetricResult<&mut Self> {
        if self.input_kind.is_none() {
            return Err(MetricError::InvalidParameter {
                name: "input_kind",
                value: "unbound".to_owned(),
                reason: "call a semantic from_* method before append or extend",
            });
        }
        self.check_input(None, values)?;
        self.feed(|metric| metric.extend(values))?;
        Ok(self)
    }

    pub fn compute(&mut self) -> Vec<(&str, Option<f64>)> {
        self.metrics
            .iter_mut()
            .map(|entry| (entry.name.as_str(), entry.metric.get_mut().compute()))
            .collect()
    }

    pub fn value(&mut self) -> Vec<(&str, Option<f64>)> {
        self.compute()
    }

    pub fn reset(&mut self) -> &mut Self {
        for entry in &mut self.metrics {
            entry.metric.get_mut().reset();
        }
        self
    }

    pub fn len(&self) -> usize {
        self.metrics
            .first()
            .map_or(0, |entry| entry.metric.get().len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn metric_names(&self) -> Vec<&str> {
        self.metrics
            .iter()
            .map(|entry| entry.name.as_str())
            .collect()
    }
}
