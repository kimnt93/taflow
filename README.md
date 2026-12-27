<p align="center">
  <h1 align="center">TAFlow</h1>
  <p align="center">
    Persistent technical analysis for Rust and Python, with O(1) per-tick
    updates where the formula permits.
  </p>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/indicators-393-blue" alt="393 indicators" />
  <img src="https://img.shields.io/badge/metrics-57-blue" alt="57 metrics" />
  <img src="https://img.shields.io/badge/TA--Lib_parity-161-blue" alt="161 TA-Lib functions" />
  <img src="https://img.shields.io/badge/correctness-328_library_%2B_65_formula-brightgreen" alt="328 classes match a function of a library, 65 a formula of this repository" />
  <img src="https://img.shields.io/badge/unsafe-zero-brightgreen" alt="zero unsafe" />
  <img src="https://img.shields.io/badge/C_deps-zero-orange" alt="zero C dependencies" />
  <img src="https://img.shields.io/badge/license-MIT-lightgrey" alt="MIT" />
</p>

TAFlow provides 393 canonical indicator classes and 57 strategy and portfolio
metrics as native Rust states with Python adapters. It covers the complete
161-function TA-Lib surface plus rolling statistics, EWM operators, volatility
estimators, market structure, patterns, and signals—without linking to TA-Lib
or another C library.

## Why TAFlow

- **More coverage than TA-Lib:** 393 indicators versus TA-Lib's 161, plus 57
  strategy, risk, trade, and portfolio metrics.
- **Verified parity:** all 161 TA-Lib-equivalent indicators match TA-Lib in the
  [correctness report](https://github.com/kimnt93/taflow/blob/main/verify/CORRECTNESS.md).
- **Faster than TA-Lib:** at 100k rows, TAFlow wins 130 of 161 comparisons and
  reaches up to **11.82× faster**. See the [benchmark report](https://github.com/kimnt93/taflow/blob/main/verify/BENCHMARK.md).
- **Built for real time:** persistent Rust states use the same API for bulk
  history and per-tick updates, without recomputing the full series.

## Features

- First-class Rust crate and native-backed Python package.
- Configuration-only constructors: create state first, then ingest data with
  bulk `extend` methods or scalar `append`.
- Persistent Rust state with O(1) scalar updates where the formula permits it.
  [Streaming](https://github.com/kimnt93/taflow/blob/main/docs/STREAMING.md#cost) names the classes whose time or memory grows,
  and with what.
- Bounded memory on a live feed: `keep_history=N` keeps the newest N outputs of a
  Python indicator.
- Optimized bulk kernels that leave the same state as chronological scalar
  replay.
- Bitwise chunk invariance across cold bulk, chunked continuation, scalar
  continuation, and reset/replay.
- `None` during scalar warm-up and aligned `NaN` values in bulk histories.
- Typed Rust value structs and Python tuples for multi-output indicators.
- All 393 classes match their reference: 316 match TA-Lib, Wickra,
  pandas-ta-classic, or Smart Money Concepts, 12 match a function of NumPy, and 65
  match a formula that is written in this repository.
- NumPy, Python list, pandas, Polars, and Arrow inputs at the Python boundary.
- Causal Python indicator graphs through `TAPipeline`.
- Persistent strategy and portfolio metrics, including `MetricPipeline`.
- Portable runtime CPU dispatch, zero `unsafe`, and zero runtime C
  dependencies.

## Install

Python 3.10 or newer. From version 0.2.0 on, the
[release on GitHub](https://github.com/kimnt93/taflow/releases) has a wheel for each
of these systems. It needs no Rust. Take the line of yours:

```bash
# Linux on x86-64
pip install "https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-manylinux_2_28_x86_64.whl"
# Linux on ARM64
pip install "https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-manylinux_2_28_aarch64.whl"
# Alpine and other Linux with musl on x86-64
pip install "https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-musllinux_1_2_x86_64.whl"
# macOS on Apple silicon
pip install "https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-macosx_11_0_arm64.whl"
# macOS on Intel
pip install "https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-macosx_10_12_x86_64.whl"
# Windows on x86-64
pip install "https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-win_amd64.whl"
```

With the Polars and Arrow adapters, put `taflow[adapters] @` before the address:

```bash
pip install "taflow[adapters] @ https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-manylinux_2_28_x86_64.whl"
```

Every other system builds the package, and so does the newest state of `main`. That
needs a Rust toolchain, 1.87 or newer:

```bash
pip install "git+https://github.com/kimnt93/taflow"
# with the Polars and Arrow adapters:
pip install "taflow[adapters] @ git+https://github.com/kimnt93/taflow"
# or, from a checkout:
make install
```

Rust from the repository:

```toml
[dependencies]
taflow = { git = "https://github.com/kimnt93/taflow" }
taflow-metrics = { git = "https://github.com/kimnt93/taflow" }
```

The packages are not yet published to PyPI or crates.io.

## Short examples

Python constructors contain configuration only; historical and live values use
the same state:

```python
from taflow import AverageTrueRange, ExponentialMovingAverage

ema = ExponentialMovingAverage(timeperiod=12).extend(close)
ema.append(next_close)
ema_history = ema.compute()
ema_latest = ema.value

atr = AverageTrueRange(timeperiod=14).extend(high, low, close)
atr_history = atr.compute()
```

Rust follows the same lifecycle. Core Rust writes aligned history into
caller-owned vectors and keeps no output history:

```rust
use taflow::indicators::{AverageTrueRange, ExponentialMovingAverage};
use taflow::stream::StreamingIndicator;

fn calculate(
    high: &[f64],
    low: &[f64],
    close: &[f64],
    next_close: f64,
) -> taflow::TaResult<()> {
    let mut ema = ExponentialMovingAverage::new(12)?;
    let mut ema_history = Vec::new();
    ema.extend_slice_into(close, &mut ema_history);
    ema.append(next_close);
    let ema_latest = ema.value();

    let mut atr = AverageTrueRange::new(14)?;
    let mut atr_history = Vec::new();
    atr.extend_slices_into(high, low, close, &mut atr_history)?;
    Ok(())
}
```

See the [Python guide](https://github.com/kimnt93/taflow/blob/main/docs/PYTHON.md) and [Rust guide](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md) for the
complete lifecycle, multi-input and multi-output examples, pipelines, metrics,
errors, and warm-up behavior.

## Python documentation

- [Python guide](https://github.com/kimnt93/taflow/blob/main/docs/PYTHON.md) — installation, class lifecycle, outputs,
  metrics, and data adapters.
- [Indicator class reference](https://github.com/kimnt93/taflow/blob/main/docs/INDICATORS.md) — all 393 full class names,
  ordered inputs, constructor configuration, outputs, and oracle mappings.
- [Metric class reference](https://github.com/kimnt93/taflow/blob/main/docs/METRICS.md) — all 57 full class names with
  Python defaults, Rust parameters, semantic inputs, outputs, and definitions.
- [Streaming lifecycle](https://github.com/kimnt93/taflow/blob/main/docs/STREAMING.md) — warm-up, continuation, chunk
  invariance, reset, and per-tick behavior.
- [`TAPipeline` reference](https://github.com/kimnt93/taflow/blob/main/docs/PIPELINES.md) — causal graphs, expressions,
  evaluation, and limitations.
- [`MetricPipeline` reference](https://github.com/kimnt93/taflow/blob/main/docs/METRIC_PIPELINE.md) — metric input
  domains, fan-out, lifecycle, and results.
- [Data input and output](https://github.com/kimnt93/taflow/blob/main/docs/DATA.md) — NumPy, Python lists, pandas, Polars,
  Arrow, and custom adapters.

## Rust documentation

- [Rust guide](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md) — crate setup, lifecycle contracts, errors, and
  native integration.
- [Indicator class reference](https://github.com/kimnt93/taflow/blob/main/docs/INDICATORS.md) — all 393 full class names,
  configuration, ordered inputs, outputs, and oracle mappings.
- [Metric class reference](https://github.com/kimnt93/taflow/blob/main/docs/METRICS.md) — all 57 full class names with
  Python defaults, explicit Rust parameters, semantic inputs, and definitions.
- [Technical analysis streaming](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md#indicator-lifecycle) — scalar
  updates, bulk slices, warm-up, continuation, and caller-owned output.
- [Metric streaming](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md#metric-streaming) — semantic input selection,
  scalar updates, bulk slices, current values, and reset.
- [Technical analysis pipelines](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md#technical-analysis-pipelines) —
  native state composition and the boundary of the Python-only `TAPipeline`.
- [`MetricPipeline` reference](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md#metricpipeline) — native metric
  ownership, named fan-out, input domains, continuation, and results.
- [Data input and output](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md#data-input-and-output) — direct
  `Vec<f64>`, Apache Arrow `Float64Array`, and Polars `Series` conversion.

## Indicators, metrics, and pipelines

| Surface | Coverage | API |
|---|---:|---|
| [Indicator classes](https://github.com/kimnt93/taflow/blob/main/docs/INDICATORS.md) | 393 canonical classes, including all 161 TA-Lib functions | Configure a class, then use `extend`, `append`, `value`, `compute`, and `reset` |
| [Metric classes](https://github.com/kimnt93/taflow/blob/main/docs/METRICS.md) | 57 strategy, risk, trade, and portfolio metrics with complete Python defaults and Rust parameters | Import standalone states from `taflow.metrics` and select the documented semantic input domain before streaming or computing |
| [`TAPipeline`](https://github.com/kimnt93/taflow/blob/main/docs/PIPELINES.md) | Causal graphs of sources, indicators, expressions, and named outputs | Shares stateful nodes across historical `extend` and live `append` evaluation |
| [`MetricPipeline`](https://github.com/kimnt93/taflow/blob/main/docs/METRIC_PIPELINE.md) | Multiple compatible metrics over one normalized input stream | Provides named fan-out, aligned lifecycle operations, and dictionary results |

The standalone class APIs are ideal for one calculation at a time. The two
pipeline APIs coordinate several calculations while keeping each indicator or
metric as the sole owner of its numerical state.

## Evaluation

| Evaluation | Indicator classes | Metric classes |
|---|---|---|
| Correctness | [Results against a library or a formula for all 393 indicator classes](https://github.com/kimnt93/taflow/blob/main/verify/CORRECTNESS.md) | [Results against a reference for all 57 metric classes](https://github.com/kimnt93/taflow/blob/main/verify/metrics/CORRECTNESS.md) |
| Benchmark | [Correctness-gated indicator timings](https://github.com/kimnt93/taflow/blob/main/verify/BENCHMARK.md) | [Correctness-gated metric timings](https://github.com/kimnt93/taflow/blob/main/verify/metrics/BENCHMARK.md) |
| Performance | [Kernel design, runtime dispatch, and optimization decisions](https://github.com/kimnt93/taflow/blob/main/docs/PERFORMANCE.md) | Native persistent states and `MetricPipeline` fan-out are covered by the metric benchmark report |

## Repository layout

```text
crates/taflow-core/     Rust indicator states and kernels
crates/taflow-metrics/  Rust strategy and portfolio metrics
crates/taflow-python/   PyO3 bindings
python/taflow/          Python adapters, pipelines, and converters
docs/                   Language guides and focused documentation
tests/                  Python API and correctness tests
verify/                 Generated correctness and benchmark reports
```

[Releasing](https://github.com/kimnt93/taflow/blob/main/docs/RELEASING.md) is the page for the
maintainer: set-up, steps and what to do when a run stops.

## License

MIT—see [LICENSE](https://github.com/kimnt93/taflow/blob/main/LICENSE).
