The examples of `docs/RUST.md` at `250740e`, version 0.1.2.

The blocks marked `ignore` need a crate that this repository does not depend on.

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

```rust
use taflow::indicators::AverageTrueRange;

fn atr(high: &[f64], low: &[f64], close: &[f64]) -> taflow::TaResult<Vec<f64>> {
    let mut state = AverageTrueRange::new(14)?;
    let mut output = Vec::with_capacity(close.len());
    state.extend_slices_into(high, low, close, &mut output)?;
    Ok(output)
}
```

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

```rust,ignore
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

```rust,ignore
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
