# TAFlow

<p>
  <img src="https://img.shields.io/badge/indicators-393-blue" alt="393 indicators" />
  <img src="https://img.shields.io/badge/metrics-57-blue" alt="57 metrics" />
  <img src="https://img.shields.io/badge/correctness-328_library_%2B_65_formula-brightgreen" alt="328 classes match a function of a library, 65 a formula of this repository" />
  <img src="https://img.shields.io/badge/license-MIT-lightgrey" alt="MIT" />
</p>

TAFlow calculates technical indicators and strategy metrics for Python and Rust. It has
393 indicator classes, among them all 161 functions of TA-Lib, and 57 metrics. The
calculation is in Rust; the Python classes pass it the data.

- One object takes the history and then each new bar. It does not calculate the history
  again. [Streaming](https://github.com/kimnt93/taflow/blob/main/docs/STREAMING.md) says what a bar costs.
- The history in one call, in parts or bar by bar gives the same bits.
- Python takes NumPy arrays, lists, pandas, Polars and Arrow.
- All 393 classes match their reference: 316 match TA-Lib, Wickra,
  pandas-ta-classic, or Smart Money Concepts, 12 match a function of NumPy, and 65
  match a formula that is written in this repository. See the
  [report](https://github.com/kimnt93/taflow/blob/main/verify/CORRECTNESS.md).
- It needs no C library such as TA-Lib, and the Rust code has no `unsafe`.

## Install

The packages are on GitHub. This installs the newest release as a ready wheel for Linux, macOS or
Windows, and later upgrades it. It needs Python 3.10 or newer and no Rust. With pip, leave out `uv`:

```bash
uv pip install --upgrade -r https://github.com/kimnt93/taflow/releases/latest/download/taflow.txt
```

For Rust 1.87 or newer, the first line gets the tag of the newest release:

```bash
TAG=$(curl -sSo /dev/null -w '%{redirect_url}' https://github.com/kimnt93/taflow/releases/latest | sed 's#.*/##')
cargo add --git https://github.com/kimnt93/taflow --tag "$TAG" taflow taflow-metrics
```

[Install](https://github.com/kimnt93/taflow/blob/main/INSTALL.md) has the command for Alpine Linux, the newest `main`,
the checks, and what to do when a command prints an error.

A coding agent can do it: [the same page](https://github.com/kimnt93/taflow/blob/main/INSTALL.md#instructions-for-a-coding-agent) has
instructions to paste. They also add and upgrade the
[taflow skill](https://github.com/kimnt93/taflow/tree/main/skills/taflow), which tells an agent how to
use the package.

## Python

```python
from taflow import ExponentialMovingAverage

close = [10.0, 11.0, 12.0, 11.0, 13.0, 14.0]

ema = ExponentialMovingAverage(timeperiod=3)
ema.extend(close)       # the history
print(ema.compute())    # one value for each bar, NaN during the warm-up

ema.append(15.0)        # a new bar
print(ema.value)        # the newest value
```

```text
[nan nan 11. 11. 12. 13.]
14.0
```

## Rust

```rust
use taflow::indicators::ExponentialMovingAverage;
use taflow::stream::StreamingIndicator;

fn main() -> taflow::TaResult<()> {
    let close = [10.0, 11.0, 12.0, 11.0, 13.0, 14.0];

    let mut ema = ExponentialMovingAverage::new(3)?;
    let mut history = Vec::new();
    ema.extend_slice_into(&close, &mut history);
    println!("{history:?}");

    ema.append(15.0);
    println!("{:?}", ema.value());
    Ok(())
}
```

```text
[NaN, NaN, 11.0, 11.0, 12.0, 13.0]
Some(14.0)
```

## Benchmark

Microseconds for a whole series, the median of 21 rounds, lower is better. **Bold** is faster
than taflow, and `-` means that the library has no such function. The NumPy column holds what a
user writes by hand.

| Indicator | Bars | taflow | TA-Lib | NumPy | Polars | pandas-ta-classic | Wickra |
|---|---:|---:|---:|---:|---:|---:|---:|
| `SimpleMovingAverage` | 1,000 | 2.43 | **2.4** | 9.01 | 86 | 122 | 32.8 |
| `SimpleMovingAverage` | 100,000 | 171 | **111** | 471 | 1,627 | 2,136 | 3,376 |
| `ExponentialMovingAverage` | 1,000 | 2.91 | 4.07 | - | 47.5 | 393 | 32.7 |
| `ExponentialMovingAverage` | 100,000 | 239 | 242 | - | 1,113 | 2,015 | 3,622 |
| `WeightedMovingAverage` | 1,000 | 3.02 | **2.39** | 13.7 | 62.5 | 9,553 | 33.4 |
| `WeightedMovingAverage` | 100,000 | 264 | **119** | 1,324 | 1,988 | 1,103,950 | 3,631 |
| `RelativeStrengthIndex` | 1,000 | 7.9 | **7.23** | - | - | 1,440 | 37.1 |
| `RelativeStrengthIndex` | 100,000 | 798 | **636** | - | - | 7,952 | 3,844 |
| `MovingAverageConvergenceDivergence` | 1,000 | 4.31 | 9.55 | - | - | 1,968 | 38.5 |
| `MovingAverageConvergenceDivergence` | 100,000 | 631 | 1,234 | - | - | 77,152 | 4,172 |
| `BollingerBands` | 1,000 | 4.86 | 6 | 34.1 | - | 1,747 | 32.4 |
| `BollingerBands` | 100,000 | 634 | **503** | 2,859 | - | 24,737 | 3,845 |
| `AverageTrueRange` | 1,000 | 8.34 | **7.28** | - | - | 1,566 | 93.1 |
| `AverageTrueRange` | 100,000 | 840 | **838** | - | - | 14,406 | 9,757 |
| `RollingStandardDeviation` | 1,000 | 3.8 | 3.97 | 21.8 | 61.7 | 321 | 33.6 |
| `RollingStandardDeviation` | 100,000 | 365 | **297** | 1,738 | 2,884 | 16,963 | 3,647 |
| `RollingMaximum` | 1,000 | 2.62 | 5.11 | 55.4 | 51.2 | - | - |
| `RollingMaximum` | 100,000 | 234 | 506 | 4,395 | 3,008 | - | - |
| `StochasticOscillator` | 1,000 | 9.89 | **9.37** | 136 | - | 2,647 | - |
| `StochasticOscillator` | 100,000 | 1,410 | **1,309** | 10,153 | - | 17,471 | - |

taflow is slower in 12 of the 76 comparisons. A second run gave another winner in 3 of them:
`SimpleMovingAverage` with 1,000 bars against TA-Lib, `ExponentialMovingAverage` with 100,000
bars against TA-Lib, `AverageTrueRange` with 100,000 bars against TA-Lib. One new bar and its
value take 0.17 to 0.35 microseconds after 100,000 bars.

taflow 0.2.0, ta-lib 0.7.1, numpy 2.4.6, polars 1.43.2, pandas-ta-classic 0.6.52, wickra 0.9.9,
Python 3.14.7; taflow from commit 792fe20a. Intel(R) Core(TM) i5-14400, Ubuntu 26.04.1 LTS, one
thread on one core, 2026-12-28. The computer was busy with other work, at a load of 22.11 to
23.37, so the numbers can be higher than on a quiet one.

To measure again: `uv run --no-sync python benches/readme_benchmark.py --core 2`

## Documents

| Page | Holds |
|---|---|
| [Install](https://github.com/kimnt93/taflow/blob/main/INSTALL.md) | install and upgrade: wheels, Git, Rust, instructions for an agent |
| [Python guide](https://github.com/kimnt93/taflow/blob/main/docs/PYTHON.md), [Rust guide](https://github.com/kimnt93/taflow/blob/main/docs/RUST.md) | how to use the classes |
| [Indicators](https://github.com/kimnt93/taflow/blob/main/docs/INDICATORS.md), [metrics](https://github.com/kimnt93/taflow/blob/main/docs/METRICS.md) | every class with its inputs, parameters and outputs |
| [Definitions](https://github.com/kimnt93/taflow/blob/main/docs/DEFINITIONS.md) | the published source of 77 classes |
| [Streaming](https://github.com/kimnt93/taflow/blob/main/docs/STREAMING.md), [data](https://github.com/kimnt93/taflow/blob/main/docs/DATA.md) | live bars, NaN, memory; pandas, Polars, Arrow |
| [`TAPipeline`](https://github.com/kimnt93/taflow/blob/main/docs/PIPELINES.md), [`MetricPipeline`](https://github.com/kimnt93/taflow/blob/main/docs/METRIC_PIPELINE.md) | several indicators or metrics in one object |
| [Performance](https://github.com/kimnt93/taflow/blob/main/docs/PERFORMANCE.md) | how the kernels work |
| Reports: [indicators](https://github.com/kimnt93/taflow/blob/main/verify/CORRECTNESS.md), [metrics](https://github.com/kimnt93/taflow/blob/main/verify/metrics/CORRECTNESS.md) | each class against its reference |
| [Changelog](https://github.com/kimnt93/taflow/blob/main/CHANGELOG.md), [contributing](https://github.com/kimnt93/taflow/blob/main/CONTRIBUTING.md), [rules for agents](https://github.com/kimnt93/taflow/blob/main/AGENTS.md), [releasing](https://github.com/kimnt93/taflow/blob/main/docs/RELEASING.md) | for work on taflow itself |

## Licence

MIT: see [LICENSE](https://github.com/kimnt93/taflow/blob/main/LICENSE).
