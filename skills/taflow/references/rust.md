# Rust

Two crates: `taflow` has the indicators, `taflow-metrics` the metrics. They need Rust 1.87
or newer. [The install page](https://github.com/kimnt93/taflow/blob/main/INSTALL.md#rust) has the
command that adds them to `Cargo.toml` from the newest release.

```rust
use taflow::indicators::{AverageTrueRange, BollingerBands, ExponentialMovingAverage};
use taflow::stream::StreamingIndicator;
use taflow::MaType;

fn main() -> taflow::TaResult<()> {
    let close = [10.0, 11.0, 12.0, 11.0, 13.0, 14.0];
    let high: Vec<f64> = close.iter().map(|price| price + 1.0).collect();
    let low: Vec<f64> = close.iter().map(|price| price - 1.0).collect();

    // One input: the methods of the trait StreamingIndicator.
    let mut ema = ExponentialMovingAverage::new(3)?;
    let mut history = Vec::new();
    ema.extend_slice_into(&close, &mut history);
    assert_eq!(history.len(), close.len());
    assert!(history[0].is_nan());
    assert_eq!(ema.append(15.0), Some(14.0));

    // Several inputs.
    let mut atr = AverageTrueRange::new(3)?;
    let mut ranges = Vec::new();
    atr.extend_slices_into(&high, &low, &close, &mut ranges)?;
    let next: Option<f64> = atr.append(16.0, 14.0, 15.0);
    assert_eq!(next, atr.value());

    // Several outputs: one vector for each, and a struct with names for a bar.
    let mut bands = BollingerBands::new(3, 2.0, 2.0, MaType::SimpleMovingAverage)?;
    let (mut upper, mut middle, mut lower) = (Vec::new(), Vec::new(), Vec::new());
    bands.extend_slices_into(&close, &mut upper, &mut middle, &mut lower);
    if let Some(bar) = bands.value() {
        assert!(bar.upper >= bar.middle && bar.middle >= bar.lower);
    }
    println!("ok");
    Ok(())
}
```

```rust
use taflow_metrics::metrics::SharpeRatio;
use taflow_metrics::NanPolicy;

fn main() -> taflow_metrics::MetricResult<()> {
    let mut sharpe = SharpeRatio::new(252.0, 0.0, NanPolicy::Omit)?;
    sharpe.from_returns(&[0.01, -0.004, 0.006, 0.002])?;
    assert!(sharpe.compute().is_some());
    println!("ok");
    Ok(())
}
```

## Differences from Python

- There are no default values: `new` takes every parameter.
- An object keeps no outputs. You own the vector that `extend_slice_into` fills, so there
  is no `keep_history` and no `compute` of an indicator.
- During the warm-up, `append` and `value` give `None`, and the vectors hold NaN.
- Slices of different length give an error, and nothing has changed.
- `TAPipeline` is only in Python. `MetricPipeline` is in both.
- The [corrected definitions](definitions.md) are methods such as
  `BarsSince::new().with_before_first(...)`. Rust gives no warning.

[The Rust guide](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md) names these
methods, and the [indicators](https://github.com/kimnt93/taflow/blob/main/docs/INDICATORS.md)
have the signature of each `new` and `append`.
