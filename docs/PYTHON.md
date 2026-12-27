# Python API

TAFlow's Python classes are thin adapters over persistent Rust states. Python
normalizes supported containers once; Rust owns validation, warm-up, rolling
state, arithmetic, output history, and scalar continuation.

## Install

Python 3.10 or newer is required. From version 0.2.0 on, the
[release on GitHub](https://github.com/kimnt93/taflow/releases) has a wheel for each
of these systems. One file serves every Python version, and it needs no Rust. Take the
line of your system:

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

The Linux wheels need glibc 2.28 or later, or musl 1.2 or later. The macOS wheels need
macOS 11 or later on Apple silicon and 10.12 or later on Intel. `pip` refuses the wheel
of another system. The page of the release shows the SHA-256 of each file.

Every other system builds the package, and so does the newest state of `main`. That
needs a Rust toolchain, 1.87 or newer:

```bash
pip install "git+https://github.com/kimnt93/taflow"
```

From a checkout, `make install` builds a release wheel and installs that file,
while `make dev` installs an editable debug build. NumPy is required. Polars and
Arrow adapters are optional. Put `taflow[adapters] @` before the address:

```bash
pip install "taflow[adapters] @ https://github.com/kimnt93/taflow/releases/download/v0.2.0/taflow-0.2.0-cp310-abi3-manylinux_2_28_x86_64.whl"
pip install "taflow[adapters] @ git+https://github.com/kimnt93/taflow"
```

## Indicator lifecycle

Every lifecycle indicator uses the same sequence:

1. Construct an empty state using configuration only.
2. Ingest one or more chronological histories with `extend`.
3. Continue with `append` as new bars arrive.
4. Read the latest output through `value` or aligned history through `compute`.
5. Call `reset` to restore fresh-state behavior with the same configuration.

```python
from taflow import ExponentialMovingAverage

ema = ExponentialMovingAverage(timeperiod=20)
assert len(ema) == 0

ema.extend(history)
ema.append(next_close)

latest = ema.value
aligned = ema.compute()
ema.reset()
```

`append`, `extend`, and `reset` mutate and return the same adapter, so fluent
calls are supported:

```python
values = ExponentialMovingAverage(timeperiod=20).extend(close).compute()
```

Historical input is deliberately invalid in a constructor. Use
`ExponentialMovingAverage(timeperiod=20)`, not
`ExponentialMovingAverage(close, timeperiod=20)`.

## Refused configuration

A constructor raises `ValueError` for a parameter that no result can come from. The
text names the parameter, its value and the reason:

```python
import math
from taflow import BollingerBands, SimpleMovingAverage

errors = []
for build in (
    lambda: SimpleMovingAverage(2**24 + 1),
    lambda: BollingerBands(5, deviations_up=math.nan),
):
    try:
        build()
    except ValueError as error:
        errors.append(str(error))
assert errors == [
    "invalid parameter: timeperiod = 16777217 (must be <= 16777216)",
    "invalid parameter: deviations_up = NaN (must not be NaN)",
]
```

- A period or any other size is at most 16,777,216 (2^24).
- NaN is refused in every parameter.
- An infinity is refused in most. [Limits of the
  configuration](RUST.md#limits-of-the-configuration) lists the parameters that take
  one, and the limits of sizes that are made of several windows.

## Definitions that change in 1.0

Thirteen classes have a keyword that chooses between two definitions. Without it you get
the one of 0.1.2 and a `FutureWarning` that names both values. From 1.0 the corrected
one is the default. Pass the keyword to choose now, without a warning:

| Class | Corrected | As in 0.1.2 | What the corrected one gives |
|---|---|---|---|
| `BarsSince` | `before_first="nan"` | `"zero"` | NaN before the first true condition, not a count from 0 |
| `SessionVolumeLevels` | `bin_size=1.0`, a width in units of the price | `None` | bins that stay in place, not a division of the range of the first bar; their number [has no limit](STREAMING.md#zone-lists) |
| `RollingCalmar` | `basis="fraction"` | `"absolute"` | the mean return of a bar over the drawdown, not the mean equity |
| `RollingRecoveryFactor` | `basis="fraction"` | `"absolute"` | the return over the drawdown, not the change of the equity |
| `BreakOfStructureChangeOfCharacter` | `structure_from="swings"` | `"bars"` | a structure of swings; with `"bars"` there is no event when `swing_length` is above 1 |
| `RollingVarianceRatio` | `ratio_of="horizons"` | `"series"` | the changes of `a - b` over `q` bars against those over one, not the variance of `a` over that of `b` |
| `ProjectionBands` | `center="bands"` | `"mean"` | the middle of the projection bands of the series, not its mean |
| `OrderBlock` | `block="candle"` | `"leg"` | the candle before the move that breaks the structure, not the whole move |
| `FractalDimension` | `rescaled_range_of="returns"` | `"prices"` | about 1.4 to 1.5 for a random walk, not 1.1; the first value comes one bar later |
| `HighestSince`, `LowestSince` | `before_first="nan"` | `"start"` | NaN before the first true condition, not the extreme since the first bar |
| `metrics.AverageDrawdown` | `peak_tolerance="rounding"` | `"zero"` | a drawdown ends also when rounding keeps the equity a last digit below its peak |
| `metrics.ConditionalDrawdownAtRisk` | `peak_tolerance="rounding"` | `"zero"` | the same |

```python
import warnings
from taflow import BarsSince

condition = [False, False, True, False]
bars = BarsSince(before_first="nan").extend(condition).compute()
np.testing.assert_array_equal(bars, [np.nan, np.nan, 0.0, 1.0])

with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    before = BarsSince().extend(condition).compute()
assert before.tolist() == [0.0, 1.0, 0.0, 1.0]
assert caught[0].category is FutureWarning
```

`ActiveZoneList.advance` changes in 1.0 too, and warns on every use.
`advance_flags` gives the new result: one flag for each zone that was active before
the bar.

## Multiple inputs and outputs

`extend` accepts series in the same order that `append` accepts scalar values.
Input lengths are checked before native state is mutated:

```python
from taflow import AverageTrueRange, Aroon

atr = AverageTrueRange(timeperiod=14).extend(high, low, close)
atr.append(float(high[-1]), float(low[-1]), float(close[-1]))

down, up = Aroon(timeperiod=14).extend(high, low).compute()
```

Single-output `compute` returns a NumPy array. Multi-output indicators return a
documented tuple of arrays. `value` returns the matching scalar or tuple and is
`None` during warm-up. When one output warms up before another, it is a tuple with
NaN in it: `KlingerVolumeOscillator` gives `(oscillator, nan)` until its signal line
starts. [Some classes](STREAMING.md#none-after-the-warm-up) give `None` after the
warm-up too.

## Warm-up and history

Histories stay aligned with input bars. Undefined warm-up positions are
`numpy.nan`; the scalar `value` property is `None` until the state is warm.
`append` remains fluent and returns the adapter. `compute` reads the native
output cache and does not replay earlier bars. That cache keeps every output until
`reset`, or the newest N with `keep_history=N`:

```python
live = SimpleMovingAverage(timeperiod=3, keep_history=2)
live.extend([1.0, 2.0, 3.0, 4.0, 5.0])
live.compute()      # array([3., 4.])
len(live)           # 5: it counts all bars
```

Every indicator takes this keyword: see [how it
works](STREAMING.md#keep-only-the-newest-outputs) and [memory](STREAMING.md#memory).

Bulk ingestion, repeated chunks, and scalar replay produce bitwise-identical
histories and leave identical continuation state. After `reset`, replaying the
same data reproduces the original result.

## Accepted data

NumPy arrays, Python lists, pandas Series, Polars Series, and Arrow arrays are
accepted, but no Arrow array of booleans. Numbers are converted to contiguous
`float64` once per `extend` call.

```python
import numpy as np
import pandas as pd
from taflow import SimpleMovingAverage

close_array = np.asarray(close, dtype=np.float64)
close_series = pd.Series(close_array)

from_array = SimpleMovingAverage(timeperiod=10).extend(close_array).compute()
from_series = SimpleMovingAverage(timeperiod=10).extend(close_series).compute()
```

See [Data input/output](DATA.md) for dataframes, output converters, Polars,
Arrow, and custom adapters.

## Indicator pipeline

`TAPipeline` builds a causal graph from source columns, configured indicators,
expressions, and named outputs. The graph feeds the instance that you pass in, so
give each node an instance of its own, and a fresh one when the graph is to start at
the first bar:

```python
from taflow import AverageTrueRange, ExponentialMovingAverage
from taflow.op import TAPipeline

pipe = TAPipeline()
high_source = pipe.source("high")
low_source = pipe.source("low")
close_source = pipe.source("close")

fast = pipe.indicator(
    "fast", ExponentialMovingAverage(timeperiod=12), close_source
)
slow = pipe.indicator(
    "slow", ExponentialMovingAverage(timeperiod=26), close_source
)
atr = pipe.indicator(
    "atr", AverageTrueRange(timeperiod=14),
    high_source, low_source, close_source,
)

pipe.output("spread", pipe.expression("spread", fast - slow))
pipe.output("atr", atr)
result = pipe.extend({"high": high, "low": low, "close": close})
```

`node[i]` picks one output of a node that gives a tuple. `skip_nan=True` keeps the
NaN of a warm-up away from the next indicator:

```python
from taflow import BollingerBands, SimpleMovingAverage

chain = TAPipeline()
price = chain.source("close")
bands = chain.indicator("bands", BollingerBands(period=20), price)
smoothed = chain.indicator(
    "smoothed", SimpleMovingAverage(timeperiod=5), bands[0], skip_nan=True
)
chain.output("upper", bands[0])
chain.output("smoothed_upper", smoothed)
result = chain.extend({"close": close})
assert np.isnan(result["smoothed_upper"][:23]).all()
assert np.isfinite(result["smoothed_upper"][23:]).all()
```

Without `skip_nan=True`, `smoothed_upper` is NaN on every bar. See
[Pipelines](PIPELINES.md) for evaluation rules, live `append`, reset, and what a
refused bar leaves behind.

The generated [indicator class reference](INDICATORS.md) lists every full
class name with its complete constructor defaults, ordered `extend` inputs,
and corresponding Rust constructor parameters.

## Metrics

Metrics also separate configuration from input selection. Select the semantic
input domain with a `from_*` method, then compute or continue the same state:

```python
import numpy as np
from taflow.metrics import SharpeRatio

returns = np.array([0.01, -0.004, 0.006, 0.002])
sharpe = SharpeRatio(
    periods_per_year=252.0,
    annual_risk_free_rate=0.03,
).from_returns(returns)

sharpe.append(0.003)
value = sharpe.compute()
```

A metric takes an input whole or not at all: when `append`, `extend` or a `from_*`
method raises, the metric is as it was before the call.

`MetricPipeline` fans one normalized input stream into several configured
metrics. See [Metric pipeline](METRIC_PIPELINE.md) for supported domains and
the complete lifecycle.

The generated [metric class reference](METRICS.md) is sorted by full class
name and lists all 57 Python constructors with default values, every supported
semantic input signature, the corresponding Rust signatures, outputs, minimum
observations, and definitions.

## Finding a class

The generated [indicator class reference](INDICATORS.md) and
[metric class reference](METRICS.md) list the canonical full class names in
alphabetical order. Both references include complete Python parameters and
defaults alongside their explicit Rust constructor parameters. Indicator
classes are exported from both `taflow` and `taflow.indicators`; metric classes
are exported from `taflow.metrics`.

[Definitions of 77 classes](DEFINITIONS.md) names the published source of each class
that has no counterpart in a library of the correctness report, and says where the
class differs from it.

## Verification

```bash
make check
uv run python scripts/verification/interfaces.py
make bench ARGS="EMA ATR"
```

Current generated evidence is available in [correctness](../verify/CORRECTNESS.md)
and [benchmark](../verify/BENCHMARK.md) reports.
