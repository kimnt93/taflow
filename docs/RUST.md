# Rust API

The `taflow` crate contains the canonical persistent indicator states. The
`taflow-metrics` crate contains persistent strategy, risk, and portfolio
metrics. Python delegates to these Rust implementations; it does not maintain a
second calculation path.

## Add the crates

Until the crates are published, use the repository or a local checkout:

```toml
[dependencies]
taflow = { git = "https://github.com/kimnt93/taflow" }
taflow-metrics = { git = "https://github.com/kimnt93/taflow" }

# Local development alternative:
# taflow = { path = "crates/taflow-core" }
# taflow-metrics = { path = "crates/taflow-metrics" }
```

The crates need Rust 1.87 or newer.

Constructors with parameters validate them and return `TaResult<Self>` or
`MetricResult<Self>`.

## Reference map

| Area | Reference |
|---|---|
| Indicator classes | [All 393 full class names, inputs, configuration, outputs, and oracle mappings](INDICATORS.md) |
| Metric classes | [All 57 full class names, complete Python defaults, explicit Rust parameters, inputs, outputs, and definitions](METRICS.md) |
| Technical analysis streaming | [Indicator lifecycle](#indicator-lifecycle) |
| Metric streaming | [Metric streaming](#metric-streaming) |
| Technical analysis pipelines | [Technical analysis pipelines](#technical-analysis-pipelines) |
| Metric pipelines | [`MetricPipeline`](#metricpipeline) |
| Data input and output | [`Vec<f64>`, Apache Arrow, and Polars](#data-input-and-output) |

## Indicator lifecycle

Rust follows the same separation as Python: constructors accept configuration,
while slices and scalar observations are supplied afterward.

```rust
use taflow::indicators::ExponentialMovingAverage;
use taflow::stream::StreamingIndicator;

fn ema(close: &[f64], next_close: f64) -> taflow::TaResult<()> {
    let mut state = ExponentialMovingAverage::new(20)?;

    let mut aligned = Vec::with_capacity(close.len());
    state.extend_slice_into(close, &mut aligned);

    let next = state.append(next_close);
    let latest = state.value();
    assert_eq!(next, latest);

    state.reset();
    assert_eq!(state.value(), None);
    Ok(())
}
```

`StreamingIndicator` supplies the common single-input lifecycle:

```rust
pub trait StreamingIndicator {
    type Output: Copy;

    fn append(&mut self, input: f64) -> Option<Self::Output>;
    fn value(&self) -> Option<Self::Output>;
    fn reset(&mut self);
    fn extend_slice_into(&mut self, inputs: &[f64], output: &mut Vec<f64>)
    where
        Self::Output: Into<f64>;
}
```

The excerpt shows the practical contract; consult the crate source or generated
Rust API documentation for exact trait bounds and default implementation.

## Why Rust has no indicator `compute()`

Core indicator states retain what the next value needs, not the outputs so far. Four
of them can keep zones or bins without a limit: see [zone
lists](STREAMING.md#zone-lists). Three keep the working arrays of a bulk call: see
[memory](STREAMING.md#memory). Bulk methods write aligned results into vectors owned by the
caller, and `value` exposes the latest result. The Python binding owns its
output cache so Python can offer `compute()` without making every Rust state
retain all prior output.

This gives Rust callers explicit control over allocation and reuse:

```rust
use taflow::indicators::SimpleMovingAverage;
use taflow::stream::StreamingIndicator;

fn chunks(close: &[f64]) -> taflow::TaResult<Vec<f64>> {
    let mut state = SimpleMovingAverage::new(10)?;
    let mut output = Vec::with_capacity(close.len());

    let split = close.len().min(100);
    state.extend_slice_into(&close[..split], &mut output);
    state.extend_slice_into(&close[split..], &mut output);
    Ok(output)
}
```

The two chunks leave the same state and bits as one full slice or chronological
calls to `append`.

## Multiple inputs

Multi-input states expose typed inherent methods. They validate aligned lengths
before mutation and write `f64::NAN` at warm-up positions:

```rust
use taflow::indicators::AverageTrueRange;

fn atr(high: &[f64], low: &[f64], close: &[f64]) -> taflow::TaResult<Vec<f64>> {
    let mut state = AverageTrueRange::new(14)?;
    let mut output = Vec::with_capacity(close.len());
    state.extend_slices_into(high, low, close, &mut output)?;
    Ok(output)
}
```

Method names reflect arity:

- `extend_slice_into` for the shared single-input trait path;
- `extend_slices_into` for inherent multi-input or multi-output paths;
- a few specialized states expose an optimized `extend_slice` that returns its
  aligned values directly.

## Multiple outputs

Scalar multi-output values use named structs rather than unlabeled tuples.
Bulk paths receive one caller-owned vector per output:

```rust
use taflow::indicators::BollingerBands;
use taflow::stream::StreamingIndicator;
use taflow::MaType;

fn bands(close: &[f64]) -> taflow::TaResult<()> {
    let mut bands = BollingerBands::new(
        20,
        2.0,
        2.0,
        MaType::SimpleMovingAverage,
    )?;
    let mut upper = Vec::new();
    let mut middle = Vec::new();
    let mut lower = Vec::new();

    bands.extend_slices_into(close, &mut upper, &mut middle, &mut lower);

    if let Some(value) = bands.value() {
        println!("{} {} {}", value.upper, value.middle, value.lower);
    }
    Ok(())
}
```

## Warm-up and errors

- `append` and `value` return `None` while a scalar state is warming up. [Some
  classes](STREAMING.md#none-after-the-warm-up) return `None` later too.
- Bulk vectors contain `f64::NAN` at aligned warm-up positions.
- A NaN in the window of an extremum gives `Some` with NaN, not `None`. The fields of
  `RollingMinMaxIndexValue` are of type `usize` and hold `usize::MAX` there.
  [NaN in the input](STREAMING.md#nan-in-the-input) names the classes.
- Invalid periods and configuration return `TaError`.
- Slices of different length return `TaError::LengthMismatch` before anything
  changes: the state, its value and the output vectors stay as they were.
- `reset` restores fresh behavior while retaining reusable allocations owned by
  the state.

Use `?` to propagate errors or match on `TaError` when an application needs
parameter-specific handling.

### Limits of the configuration

A constructor returns a state or `TaError::InvalidParameter`, which has the name
of the parameter as Python spells it, its value and the reason.

- **Sizes.** A period, a lag, a number of buckets or any other number that sizes
  a window is at most 2^24: 16,777,216 is accepted, 16,777,217 is refused. The
  same limit holds for `Window::new`, for `window + 2 * max_lag` of
  `RollingLeadLagCrossCorrelation`, and for the number of weights of `FracDiff`.
- **Sizes made of several windows** are at most 2^27 values in total. The periods
  from `min_period` to `max_period` of `VariablePeriodMovingAverage` add up to at
  most that, `RollingCointegration` takes at most 11,584 lags, and
  `RollingGrangerCausality` a lag of at most 5,792.
- **NaN** is refused in every parameter.
- **An infinity** is refused when, on moving prices, it gives a NaN that `1e300`
  does not give, or only NaN. An infinite output is a result, and a NaN from a
  window without movement (infinity times 0) is no reason to refuse: with
  `deviations_up` at infinity, the upper band of `BollingerBands` is infinite, and
  NaN where the prices stand still. These parameters take an infinity, and all
  others refuse it:

| Class | `f64::INFINITY` | `f64::NEG_INFINITY` |
|---|---|---|
| `BollingerBands` | `deviations_up`, `deviations_down` | `deviations_up`, `deviations_down` |
| `CumulativeSumControlChart`, `FracDiff`, `OrderBlock` | `threshold` | |
| `InverseFisherTransform` | `scale` | `scale` |
| `JurikMovingAverage` | `phase` | `phase` |
| `KalmanHedgeRatio` | `observation_variance` | |
| `KeltnerChannels`, `ParabolicMovingAverageStop` | `multiplier` | `multiplier` |
| `ParabolicSar` | `acceleration`, `maximum` | `acceleration`, `maximum` |
| `ParabolicSarExtended` | all eight | all eight |
| `RollingOmegaRatio` | `threshold` | `threshold` |
| `RollingStandardDeviation`, `RollingVariance` | `nbdev` | `nbdev` |
| `SignedPower` | `exponent` | `exponent` |
| `Squeeze` | `bb_std`, `kc_scalar` | |
| `SqueezePro` | `bb_std`, `kc_scalar_wide` | |
| `Supertrend` | `multiplier` | |

A huge finite number does not replace a refused infinity: `1e300` as `sigma` of
`ArnaudLegouxMovingAverage` or as `volume_factor` of `TripleExponentialAverage` is
accepted, and every output is NaN.

### Methods and constructors that refuse

Five states had a bulk method that cut its slices to the shortest one, and four
states had a constructor that took everything. They keep these, marked
`#[deprecated]` since 0.2.0, with the same results. Use the new ones:

| State | Deprecated | Use |
|---|---|---|
| `AverageDirectionalIndex`, `AverageDirectionalIndexRating`, `PlusDirectionalIndicator` | `extend_slices_into` | `try_extend_slices_into` |
| `ParabolicSar`, `ParabolicSarExtended` | `extend_slice_into` | `try_extend_slice_into` |
| `ParabolicSar`, `ParabolicSarExtended`, `OpeningRange`, `SignedPower` | `new` | `try_new` |

```rust
use taflow::indicators::{AverageDirectionalIndex, ParabolicSar};
use taflow::TaError;

fn refused(high: &[f64], low: &[f64], close: &[f64]) -> taflow::TaResult<()> {
    let mut state = AverageDirectionalIndex::new(14)?;
    let mut output = Vec::new();

    let short = &low[..low.len() / 2];
    let answer = state.try_extend_slices_into(high, short, close, &mut output);
    assert!(matches!(answer, Err(TaError::LengthMismatch { .. })));
    assert!(output.is_empty());

    state.try_extend_slices_into(high, low, close, &mut output)?;
    assert_eq!(output.len(), high.len());

    assert!(ParabolicSar::try_new(f64::NAN, 0.2).is_err());
    assert!(AverageDirectionalIndex::new(16_777_217).is_err());
    Ok(())
}
```

These items are deprecated since 0.2.0 too. No indicator uses them:

| Item | Use |
|---|---|
| `traits::ParamDefault`, `traits::ParamDef`, `traits::IndicatorFlags`, `traits::IndicatorInfo` | nothing replaces them |
| `common::OhlcvInputs` with `close_only`, `hlc` and `full` | a slice for each input |
| `common::fill_nan_prefix` | `slice::fill` on the first `lookback.min(output.len())` elements |
| `common::validate_length` | `len > lookback` |

### Choosing a definition

Some classes have a corrected definition beside the one of 0.1.2. The constructor
`new` gives that of 0.1.2, without a warning. These methods choose:

| State | Method | Corrected |
|---|---|---|
| `BarsSince` | `with_before_first` | `BeforeFirst::Nan` |
| `SessionVolumeLevels` | `with_bin_size(bin_size, value_area)`, a constructor | bins of a fixed width |
| `RollingCalmar`, `RollingRecoveryFactor` | `with_basis` | `EquityBasis::Fraction` |
| `BreakOfStructureChangeOfCharacter` | `with_structure_from` | `StructureFrom::Swings` |
| `RollingVarianceRatio` | `with_ratio_of` | `VarianceRatioOf::Horizons` |
| `ProjectionBands` | `with_center` | `ProjectionCenter::Bands` |
| `OrderBlock` | `with_extent` | `OrderBlockExtent::Candle` |
| `FractalDimension` | `with_rescaled_range_of` | `RescaledRangeOf::Returns` |
| `HighestSince`, `LowestSince` | `with_before_first` | `ExtremeBeforeFirst::Nan` |
| `AverageDrawdown`, `ConditionalDrawdownAtRisk` of `taflow-metrics` | `with_peak_tolerance` | `primitives::PeakTolerance::Rounding` |
| `ActiveZoneList` | `advance_flags` in place of `advance` | a flag for each zone that was active before the bar |

`FairValueGap::with_max_zones(50)` is a constructor that keeps at most 50 open gaps.
`stream::session_changes` compares identifiers of any type as they are, and
`stream::session_flags` takes `f64`. The [Python
guide](PYTHON.md#definitions-that-change-in-10) says what each definition gives.

```rust
use taflow::indicators::{BarsSince, BeforeFirst, EquityBasis, FairValueGap, RollingCalmar};
use taflow::stream::session_changes;

fn choices() -> taflow::TaResult<()> {
    let mut bars = BarsSince::new().with_before_first(BeforeFirst::Nan);
    assert_eq!(bars.append(false), None);
    assert_eq!(bars.append(true), Some(0.0));

    let _calmar = RollingCalmar::new(14)?.with_basis(EquityBasis::Fraction);
    let _gaps = FairValueGap::with_max_zones(50)?;

    assert_eq!(session_changes(&[7_i64, 7, 8]), [true, false, true]);
    Ok(())
}
```

## Metric reference

Metric constructors also contain configuration only. A `from_*` method binds
the semantic input domain and ingests the initial slice:

```rust
use taflow_metrics::metrics::SharpeRatio;
use taflow_metrics::NanPolicy;

fn sharpe(returns: &[f64], next: f64) -> taflow_metrics::MetricResult<Option<f64>> {
    let mut state = SharpeRatio::new(252.0, 0.03, NanPolicy::Omit)?;
    state.from_returns(returns)?;
    state.append(next)?;
    Ok(state.compute())
}
```

All metric states are exported under `taflow_metrics::metrics::*`. The
generated [metric class reference](METRICS.md) lists all 57 full class names in
alphabetical order with complete Python defaults, explicit Rust constructor
and semantic-input parameters, outputs, minimum observations, and definitions.

### Metric streaming

Select the input domain once with `from_returns`, `from_log_returns`,
`from_equity`, or `from_pnl`. An empty initial slice creates a live state;
`append` adds one observation, `extend` adds a slice, `value` and `compute`
return the current result, and `reset` preserves configuration while restoring
fresh-state behavior.

```rust
use taflow_metrics::metrics::SharpeRatio;
use taflow_metrics::NanPolicy;

fn live_metric(returns: &[f64]) -> taflow_metrics::MetricResult<Option<f64>> {
    let mut sharpe_ratio = SharpeRatio::new(252.0, 0.03, NanPolicy::Omit)?;
    sharpe_ratio.from_returns(&[])?;

    for &period_return in returns {
        sharpe_ratio.append(period_return)?;
    }

    let current = sharpe_ratio.value();
    sharpe_ratio.reset();
    sharpe_ratio.extend(returns)?;
    assert_eq!(sharpe_ratio.compute(), current);
    Ok(current)
}
```

## Technical analysis pipelines

The Rust core currently exposes indicator states rather than a graph-owning
pipeline type. Compose full indicator classes directly and advance each state
in dependency order. The Python-only [`TAPipeline`](PIPELINES.md) adds named
sources, expressions, shared-node evaluation, and dictionary outputs over
these same native states.

```rust
use taflow::indicators::ExponentialMovingAverage;
use taflow::stream::StreamingIndicator;

fn moving_average_spread(close: &[f64]) -> taflow::TaResult<Vec<f64>> {
    let mut fast_moving_average = ExponentialMovingAverage::new(12)?;
    let mut slow_moving_average = ExponentialMovingAverage::new(26)?;
    let mut spread = Vec::with_capacity(close.len());

    for &price in close {
        let fast_value = fast_moving_average.append(price);
        let slow_value = slow_moving_average.append(price);
        spread.push(match (fast_value, slow_value) {
            (Some(fast_value), Some(slow_value)) => fast_value - slow_value,
            _ => f64::NAN,
        });
    }

    Ok(spread)
}
```

## `MetricPipeline`

The native `MetricPipeline` owns several configured metric states and fans out
one selected returns, log-returns, equity, or period-profit-and-loss stream.

```rust
use taflow_metrics::metrics::{SharpeRatio, SortinoRatio};
use taflow_metrics::{MetricPipeline, NanPolicy};

fn metric_report(
    returns: &[f64],
) -> taflow_metrics::MetricResult<Vec<(String, Option<f64>)>> {
    let mut metric_pipeline = MetricPipeline::new();
    metric_pipeline
        .add(
            "sharpe_ratio",
            SharpeRatio::new(252.0, 0.03, NanPolicy::Omit)?,
        )?
        .add(
            "sortino_ratio",
            SortinoRatio::new(252.0, 0.0, NanPolicy::Omit)?,
        )?
        .from_returns(returns)?;

    Ok(metric_pipeline
        .compute()
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect())
}
```

A metric takes an input whole or not at all. So does the pipeline: when a metric of
this crate refuses an input, no metric has changed. A `PipelineMetric` that you wrote
cannot be asked first. The pipeline feeds yours before those of the crate, once none
of these refuses. When yours fails, the ones of yours that were added before it have
taken the input, and no metric of the crate has.

See the [`MetricPipeline` guide](METRIC_PIPELINE.md) for input-domain rules,
supported metric classes, continuation, and reset behavior.

## Data input and output

The core crates deliberately depend on slices and caller-owned `Vec` output,
so applications can interoperate with their chosen container libraries without
making Polars or Apache Arrow mandatory TAFlow dependencies.

### Rust vectors

Borrow a `Vec<f64>` as a slice and write directly into another reusable
`Vec<f64>`:

```rust
use taflow::indicators::SimpleMovingAverage;
use taflow::stream::StreamingIndicator;

fn vector_output(close: &Vec<f64>) -> taflow::TaResult<Vec<f64>> {
    let mut simple_moving_average = SimpleMovingAverage::new(10)?;
    let mut output = Vec::with_capacity(close.len());
    simple_moving_average.extend_slice_into(close.as_slice(), &mut output);
    Ok(output)
}
```

### Apache Arrow

A null-free `Float64Array` exposes its values as a contiguous slice. Moving the
output `Vec<f64>` into a `Float64Array` reuses its allocation.

```rust
use arrow_array::{Array, Float64Array};
use taflow::indicators::SimpleMovingAverage;
use taflow::stream::StreamingIndicator;

fn arrow_output(close: &Float64Array) -> taflow::TaResult<Float64Array> {
    assert_eq!(close.null_count(), 0, "TAFlow inputs must not contain Arrow nulls");

    let mut simple_moving_average = SimpleMovingAverage::new(10)?;
    let mut output = Vec::with_capacity(close.len());
    simple_moving_average.extend_slice_into(close.values(), &mut output);
    Ok(Float64Array::from(output))
}
```

Use Arrow nulls only after defining an application-level null policy. TAFlow
uses `f64::NAN` for aligned indicator warm-up, which is distinct from an Arrow
validity bitmap.

### Polars

Rechunk a `Float64` `Series` before borrowing a contiguous slice. `cont_slice`
rejects nulls or a non-contiguous layout; constructing the result `Series` from
the output vector transfers it to Polars.

```rust
use polars::prelude::*;
use taflow::indicators::SimpleMovingAverage;
use taflow::stream::StreamingIndicator;

fn polars_output(close: &Series) -> PolarsResult<Series> {
    let close = close.rechunk();
    let close = close.f64()?;
    let values = close.cont_slice()?;

    let mut simple_moving_average =
        SimpleMovingAverage::new(10).expect("the fixed period is valid");
    let mut output = Vec::with_capacity(values.len());
    simple_moving_average.extend_slice_into(values, &mut output);
    Ok(Series::new("simple_moving_average_10".into(), output))
}
```

Polars and Apache Arrow are application dependencies, not features of the
`taflow` or `taflow-metrics` crates. See the current
[Polars `Series` documentation](https://docs.rs/polars/latest/polars/series/struct.Series.html)
and [Apache Arrow `Float64Array` documentation](https://docs.rs/arrow-array/latest/arrow_array/type.Float64Array.html)
for container-specific version details.

## Modules and names

- Indicator states: `taflow::indicators::*`
- Shared single-input trait: `taflow::stream::StreamingIndicator`
- Moving-average selection: `taflow::MaType`
- Indicator errors: `taflow::{TaError, TaResult}`
- Metrics: `taflow_metrics::metrics::*`
- Metric pipeline: `taflow_metrics::MetricPipeline`
- Metric errors and input policy: `taflow_metrics::{MetricError, MetricResult,
  NanPolicy}`

Canonical names use complete descriptive words and map one-to-one to files in
`crates/taflow-core/src/indicators/`. The [indicator catalog](INDICATORS.md)
provides the shared class inventory and external oracle mapping; Rust method
signatures are authoritative in the corresponding implementation module.

## Build, test, and benchmark

```bash
cargo test --workspace
cargo fmt --all --check
cargo bench -p taflow
```

Repository-wide correctness and cross-library benchmarks are driven through the
canonical Python boundary so each Rust kernel is checked together with its
binding and public adapter:

```bash
make check
make bench
```

See [correctness](../verify/CORRECTNESS.md),
[benchmark](../verify/BENCHMARK.md), and [performance](PERFORMANCE.md) for the
current evidence and optimization contract.
