//! Every metric and the pipeline behind one trait.

use taflow_metrics::metrics::*;
use taflow_metrics::{MetricError, MetricPipeline, MetricResult, NanPolicy, PipelineMetric};

/// One observation; the second number is the benchmark of a paired metric.
pub type Row = [f64; 2];

/// What a `from_*` method takes. P&L has the capital of both sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Returns,
    LogReturns,
    Equity,
    Pnl(Row),
    RawPnl,
    Trades,
    Positions,
    Weights,
    Contributions,
    /// The first numbers are the weights, the second the variances.
    Matrix,
}

/// A row of numbers for each side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Series(pub Vec<f64>, pub Vec<f64>);

impl Series {
    pub fn of(rows: &[Row]) -> Self {
        Self(
            rows.iter().map(|row| row[0]).collect(),
            rows.iter().map(|row| row[1]).collect(),
        )
    }
}

pub trait Subject {
    fn select(&mut self, input: Input, series: &Series) -> MetricResult<()>;
    fn append(&mut self, row: Row) -> MetricResult<()>;
    fn extend(&mut self, series: &Series) -> MetricResult<()>;
    fn reset(&mut self);
    /// The bits of the value, or `None`, for each metric of the subject.
    fn values(&mut self) -> Vec<Option<u64>>;
    /// All that can be seen: the values, the length and every private field.
    fn look(&mut self) -> String;
}

/// A value as bits. A count is a number as well.
trait Bits {
    fn bits(self) -> u64;
}

impl Bits for f64 {
    fn bits(self) -> u64 {
        if self.is_nan() {
            f64::NAN.to_bits()
        } else {
            self.to_bits()
        }
    }
}

impl Bits for usize {
    fn bits(self) -> u64 {
        (self as f64).to_bits()
    }
}

#[derive(Clone, Copy)]
pub struct Class {
    pub name: &'static str,
    pub paired: bool,
    pub inputs: &'static [Input],
    pub make: fn(NanPolicy) -> Box<dyn Subject>,
}

const RETURN_INPUTS: &[Input] = &[
    Input::Returns,
    Input::LogReturns,
    Input::Equity,
    Input::Pnl([100.0, 50.0]),
];

macro_rules! subject {
    ($metric:ident, $me:ident, $series:ident, $row:ident, [$($input:pat => $select:expr),+ $(,)?],
     $append:expr, $extend:expr) => {
        impl Subject for $metric {
            fn select(&mut self, input: Input, $series: &Series) -> MetricResult<()> {
                let $me = self;
                match input {
                    $($input => $select.map(|_| ()),)+
                    other => panic!("{} has no {other:?}", stringify!($metric)),
                }
            }
            fn append(&mut self, $row: Row) -> MetricResult<()> {
                let $me = self;
                $append.map(|_| ())
            }
            fn extend(&mut self, $series: &Series) -> MetricResult<()> {
                let $me = self;
                $extend.map(|_| ())
            }
            fn reset(&mut self) {
                <$metric>::reset(self);
            }
            fn values(&mut self) -> Vec<Option<u64>> {
                vec![self.value().map(Bits::bits)]
            }
            fn look(&mut self) -> String {
                format!("{:?} of {}: {self:?}", self.values(), self.len())
            }
        }
    };
}

/// The arms name the metric and the series, so both names come with them.
macro_rules! single {
    ($classes:ident, $inputs:expr, $me:ident, $series:ident, $arms:tt,
     $($metric:ident($($argument:expr),*)),+ $(,)?) => {
        $(subject!($metric, $me, $series, row, $arms, $me.append(row[0]), $me.extend(&$series.0));)+

        fn $classes() -> Vec<Class> {
            vec![$(Class {
                name: stringify!($metric),
                paired: false,
                inputs: $inputs,
                make: |policy| Box::new($metric::new($($argument,)* policy).unwrap()),
            }),+]
        }
    };
}

macro_rules! paired {
    ($classes:ident, $($metric:ident($($argument:expr),*)),+ $(,)?) => {
        $(subject!(
            $metric, me, series, row,
            [
                Input::Returns => me.from_returns(&series.0, &series.1),
                Input::LogReturns => me.from_log_returns(&series.0, &series.1),
                Input::Equity => me.from_equity(&series.0, &series.1),
                Input::Pnl(capital) =>
                    me.from_pnl(&series.0, &series.1, capital[0], capital[1]),
            ],
            me.append(row[0], row[1]), me.extend(&series.0, &series.1)
        );)+

        fn $classes() -> Vec<Class> {
            vec![$(Class {
                name: stringify!($metric),
                paired: true,
                inputs: RETURN_INPUTS,
                make: |policy| Box::new($metric::new($($argument,)* policy).unwrap()),
            }),+]
        }
    };
}

// The metrics of one series that take every kind of return.
single!(
    return_classes, RETURN_INPUTS,
    me, series, [
        Input::Returns => me.from_returns(&series.0),
        Input::LogReturns => me.from_log_returns(&series.0),
        Input::Equity => me.from_equity(&series.0),
        Input::Pnl(capital) => me.from_pnl(&series.0, capital[0]),
    ],
    AnnualizedReturn(252.0), AnnualizedVolatility(252.0), AverageDrawdown(),
    CalmarRatio(252.0), ConditionalDrawdownAtRisk(0.8),
    DeflatedSharpeRatio(252.0, 0.03, 5, 0.5), DownsideDeviation(252.0, 0.02),
    EntropicValueAtRisk(0.1), GainToPainRatio(), HistoricalExpectedShortfall(0.1),
    HistoricalValueAtRisk(0.1), MaximumDrawdown(), MaximumDrawdownDuration(),
    ModifiedSharpeRatio(252.0, 0.03, 0.95), OmegaRatio(252.0, 0.02), PainIndex(),
    PainRatio(252.0, 0.03), ParametricExpectedShortfall(0.1), ParametricValueAtRisk(0.1),
    ProbabilisticSharpeRatio(252.0, 0.03, 0.5), RecoveryFactor(), SharpeRatio(252.0, 0.03),
    SortinoRatio(252.0, 0.02), StabilityOfTimeSeries(), TailRatio(), TotalReturn(),
    UlcerIndex(), UlcerPerformanceIndex(),
);

paired!(
    paired_classes,
    Alpha(252.0, 0.03),
    Beta(),
    CaptureRatio(252.0),
    CoefficientOfDetermination(),
    DownMarketCaptureRatio(252.0),
    InformationRatio(252.0, true),
    TrackingError(252.0, true),
    TreynorRatio(252.0, 0.03),
    UpDownCaptureRatio(252.0),
    UpMarketCaptureRatio(252.0),
);

single!(
    trade_or_return_classes, &[Input::Returns, Input::RawPnl, Input::Trades],
    me, series, [
        Input::Returns => me.from_returns(&series.0),
        Input::RawPnl => me.from_pnl(&series.0),
        Input::Trades => me.from_trades(&series.0),
    ],
    AverageLoss(), AverageWin(), BreakevenRate(), LongestLosingStreak(),
    LongestWinningStreak(), PayoffRatio(), ProfitFactor(), WinRate(),
);

single!(
    trade_or_pnl_classes, &[Input::RawPnl, Input::Trades],
    me, series, [
        Input::RawPnl => me.from_pnl(&series.0),
        Input::Trades => me.from_trades(&series.0),
    ],
    Expectancy(), GrossLoss(), GrossProfit(), NetProfit(),
);

single!(
    kelly_classes, &[Input::Returns, Input::Trades],
    me, series, [
        Input::Returns => me.from_returns(&series.0),
        Input::Trades => me.from_trades(&series.0),
    ],
    CompositeProfitabilityConsistencyIndex(), KellyCriterion(),
);

single!(
    return_only_classes, &[Input::Returns],
    me, series, [Input::Returns => me.from_returns(&series.0)],
    CommonSenseRatio(),
);

single!(
    trade_only_classes, &[Input::Trades],
    me, series, [Input::Trades => me.from_trades(&series.0)],
    SystemQualityNumber(),
);

single!(
    exposure_classes, &[Input::Returns, Input::Positions],
    me, series, [
        Input::Returns => me.from_returns(&series.0),
        Input::Positions => me.from_positions(&series.0),
    ],
    Exposure(),
);

single!(
    weight_classes, &[Input::Weights],
    me, series, [Input::Weights => me.from_weights(&series.0)],
    Turnover(),
);

single!(
    contribution_classes, &[Input::Contributions, Input::Matrix],
    me, series, [
        Input::Contributions => me.from_risk_contributions(&series.0),
        Input::Matrix => {
            let count = series.0.len();
            let mut covariance = vec![0.0; count * count];
            for (place, &variance) in series.1.iter().enumerate() {
                covariance[place * count + place] = variance;
            }
            me.from_weights_and_covariance(&series.0, &covariance)
        },
    ],
    EffectiveNumberOfBets(),
);

/// Those that take equity and returns, of one series or of two.
pub fn equity_classes() -> Vec<Class> {
    [return_classes(), paired_classes()].concat()
}

pub fn classes() -> Vec<Class> {
    [
        equity_classes(),
        trade_or_return_classes(),
        trade_or_pnl_classes(),
        kelly_classes(),
        return_only_classes(),
        trade_only_classes(),
        exposure_classes(),
        weight_classes(),
        contribution_classes(),
    ]
    .concat()
}

/// The reason of a refusal by a metric that a user wrote.
pub const NO_SEVEN: &str = "the metric of the user takes no 7";

/// A metric that a user wrote: it knows what it took, and may refuse a 7.
struct Foreign {
    taken: Vec<f64>,
    takes_seven: bool,
}

impl Foreign {
    fn take(&mut self, values: &[f64]) -> MetricResult<()> {
        if !self.takes_seven && values.contains(&7.0) {
            return Err(MetricError::InvalidParameter {
                name: "value",
                value: "7".to_owned(),
                reason: NO_SEVEN,
            });
        }
        self.taken.extend(values);
        Ok(())
    }
}

impl PipelineMetric for Foreign {
    fn supports(&self, _: taflow_metrics::MetricPipelineInputKind) -> bool {
        true
    }
    fn from_returns(&mut self, values: &[f64]) -> MetricResult<()> {
        self.take(values)
    }
    fn from_log_returns(&mut self, values: &[f64]) -> MetricResult<()> {
        self.take(values)
    }
    fn from_equity(&mut self, values: &[f64]) -> MetricResult<()> {
        self.take(values)
    }
    fn from_pnl(&mut self, values: &[f64], _: f64) -> MetricResult<()> {
        self.take(values)
    }
    fn append(&mut self, value: f64) -> MetricResult<()> {
        self.take(&[value])
    }
    fn extend(&mut self, values: &[f64]) -> MetricResult<()> {
        self.take(values)
    }
    fn compute(&mut self) -> Option<f64> {
        Some(self.taken.iter().filter(|value| !value.is_nan()).sum())
    }
    fn reset(&mut self) {
        self.taken.clear();
    }
    fn len(&self) -> usize {
        self.taken.len()
    }
}

/// What a metric of a pipeline took on its own, before it was added.
pub type Before = Option<(Input, Series)>;

/// Metrics of a pipeline by their place in [`pipeline`]; the two places after the
/// last one are metrics of a user, of which the first refuses a 7.
pub type Members = Vec<(usize, NanPolicy, Before)>;

macro_rules! add {
    ($pipeline:ident, $name:expr, $place:expr, $policy:expr, $before:expr;
     $($metric:ident($($argument:expr),*)),+ $(,)?) => {{
        let mut place = 0;
        $(
            if place == $place {
                let mut metric = $metric::new($($argument,)* $policy).unwrap();
                if let Some((input, series)) = $before {
                    // A refused feed leaves the metric as new.
                    let _ = Subject::select(&mut metric, *input, series);
                }
                $pipeline.add($name, metric).unwrap();
            }
            place += 1;
        )+
        if place <= $place {
            let takes_seven = $place > place;
            let taken = Vec::new();
            $pipeline.add($name, Foreign { taken, takes_seven }).unwrap();
        }
    }};
}

pub const PIPELINE_METRICS: usize = 27;

pub fn pipeline(members: &Members) -> MetricPipeline {
    let mut pipeline = MetricPipeline::new();
    for (number, (place, policy, before)) in members.iter().enumerate() {
        add!(
            pipeline, format!("{number}"), *place, *policy, before;
            SharpeRatio(252.0, 0.03), ConditionalDrawdownAtRisk(0.8), TotalReturn(),
            EntropicValueAtRisk(0.1), DeflatedSharpeRatio(252.0, 0.03, 5, 0.5),
            AnnualizedReturn(252.0), AnnualizedVolatility(252.0), AverageDrawdown(),
            CalmarRatio(252.0), DownsideDeviation(252.0, 0.02), GainToPainRatio(),
            HistoricalExpectedShortfall(0.1), HistoricalValueAtRisk(0.1), MaximumDrawdown(),
            ModifiedSharpeRatio(252.0, 0.03, 0.95), OmegaRatio(252.0, 0.02), PainIndex(),
            PainRatio(252.0, 0.03), ParametricExpectedShortfall(0.1), ParametricValueAtRisk(0.1),
            ProbabilisticSharpeRatio(252.0, 0.03, 0.5), RecoveryFactor(),
            SortinoRatio(252.0, 0.02), StabilityOfTimeSeries(), TailRatio(), UlcerIndex(),
            UlcerPerformanceIndex(),
        );
    }
    pipeline
}

impl Subject for MetricPipeline {
    fn select(&mut self, input: Input, series: &Series) -> MetricResult<()> {
        match input {
            Input::Returns => self.from_returns(&series.0),
            Input::LogReturns => self.from_log_returns(&series.0),
            Input::Equity => self.from_equity(&series.0),
            Input::Pnl(capital) => self.from_pnl(&series.0, capital[0]),
            other => panic!("a pipeline has no {other:?}"),
        }
        .map(|_| ())
    }
    fn append(&mut self, row: Row) -> MetricResult<()> {
        MetricPipeline::append(self, row[0]).map(|_| ())
    }
    fn extend(&mut self, series: &Series) -> MetricResult<()> {
        MetricPipeline::extend(self, &series.0).map(|_| ())
    }
    fn reset(&mut self) {
        MetricPipeline::reset(self);
    }
    fn values(&mut self) -> Vec<Option<u64>> {
        self.compute()
            .into_iter()
            .map(|(_, value)| value.map(Bits::bits))
            .collect()
    }
    fn look(&mut self) -> String {
        format!("{:?} of {}", self.values(), self.len())
    }
}
