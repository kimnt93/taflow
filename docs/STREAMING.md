# Streaming

Streaming is what TAFlow is built around. Every indicator keeps its state in
Rust, so `append(bar)` never reads the whole history again. For all classes but
four, the time of a bar does not grow with the number of bars before it: the
four keep [zones or bins without a limit](#zone-lists). For most classes it does
not grow with the period either. [Cost](#cost) names the others.

The docs check runs the examples on this page, except the one of
`AverageTrueRange`, which only shows the calls, and those that need a live feed or
data of several symbols.

## The lifecycle

Every one of the 393 indicator classes exposes the same six operations:

```python
from taflow import ExponentialMovingAverage

ema = ExponentialMovingAverage(timeperiod=20)

ema.extend(history)        # backfill a whole array
ema.append(next_close)     # update for one new bar

ema.value                  # latest value, or None during warm-up
ema.compute()              # a copy of the full aligned series
len(ema)                   # bars consumed so far
ema.reset()                # clear state and history, in place
```

`append` returns the indicator itself, so calls chain:
`ema.append(a).append(b)`.

Multi-series indicators take historical and scalar inputs in the same ordered
`extend`/`append` contract; constructors contain configuration only:

```python
from taflow import AverageTrueRange

atr = AverageTrueRange(timeperiod=14)
atr.extend(high_history, low_history, close_history)
atr.append(high_tick, low_tick, close_tick)
```

## Warm-up

An indicator cannot produce a value until it has seen enough bars. During that
period `value` is `None` and `compute()` reports `NaN`, so the output series
always lines up index-for-index with the input:

```python
sma = SimpleMovingAverage(timeperiod=30)
sma.extend(close)                 # 500 bars


out = sma.compute()
len(out)                          # 500 — same length as the input
np.isnan(out[:29]).all()          # True  — warm-up
np.isnan(out[29])                 # False — first real value
```

In a live loop, `value is None` means that this bar has no value. Skip the bar and
go on: for most classes that is the warm-up, but [some give `None`
later](#none-after-the-warm-up). `value` can also be NaN: see below.

## NaN in the input

What a NaN does depends on the class:

- **The extrema of a window** give NaN while the window holds a NaN, and numbers
  again once it has left. These are `RollingMaximum`, `RollingMinimum`,
  `RollingMinMax`, `RollingMidpoint`, `RollingMidprice`, `RollingMaximumIndex`,
  `RollingMinimumIndex`, `RollingMinMaxIndex`, `Donchian`, `WilliamsPercentR`,
  `Aroon` and `AroonOscillator`.
- **`StochasticOscillator` and `FastStochasticOscillator`** do the same for a NaN
  in `high` or `low`, and then their averages warm up again. A NaN in `close`
  alone silences the averages until `reset()`.
- **Many running sums and averages** stay NaN until `reset()`, such as
  `SimpleMovingAverage` and `ExponentialMovingAverage`. The
  [pipeline guide](PIPELINES.md#chaining-indicators) lists all of them that have
  one input, and shows how `skip_nan=True` keeps NaN away.

```python
from taflow import RollingMaximum

highest = RollingMaximum(timeperiod=3).extend([1.0, np.nan, 5.0, 2.0, 3.0, 4.0])
np.testing.assert_array_equal(
    highest.compute(), [np.nan, np.nan, np.nan, np.nan, 5.0, 4.0]
)
```

### `None` after the warm-up

For most classes, `value` stays a number or NaN once it has had its first value.
These give `None` again, and NaN in `compute()`:

| Class | `value` is `None` |
|---|---|
| `KlingerVolumeOscillator` | from a NaN or an infinity in any input until `reset()` |
| `RollingConditionalValueAtRisk`, `RollingKellyCriterion`, `RollingOmegaRatio`, `RollingProfitFactor`, `RollingTreynorRatio`, `RollingValueAtRisk` | on a bar whose input is NaN or infinite |
| `RollingPairwiseBeta` | on a bar with a price that is NaN, infinite or not above 0, and on the next bar |
| `RollingCalmar` and `RollingRecoveryFactor` with `basis="fraction"`, `RollingVarianceRatio` with `ratio_of="horizons"` | while the window holds a NaN or an infinity |
| `ProjectionBands` with `center="bands"` | while the window holds a NaN or an infinity |
| `FractalDimension` with `rescaled_range_of="returns"` | while the window holds a price that is NaN, infinite or not above 0 |
| `OrnsteinUhlenbeckHalfLife` | while the window holds a NaN or an infinity, and on clean prices when they do not return to a mean |
| `ZigZag` | on each bar that does not confirm a swing, so on most bars |

A loop that waits for a value of `KlingerVolumeOscillator` after a NaN waits for
ever: call `reset()` and feed it again.

## Backfill, then go live

The normal production shape: load history once, then feed the feed.

```python
ema = ExponentialMovingAverage(timeperiod=20)
ema.extend(history)                       # thousands of bars, one call

for tick in live_feed():                  # then one bar at a time, forever
    ema.append(tick.close)
    if ema.value is not None and ema.value > tick.close:
        ...
```

The object keeps every output for `compute()`. For a feed that never ends, tell it
[how many to keep](#keep-only-the-newest-outputs).

This is safe because of **chunk invariance**: the state after `extend(history)`
is bit-for-bit what it would be after appending each of those bars
individually. Splitting the input differently never changes a result:

```python
whole = SimpleMovingAverage(timeperiod=14); whole.extend(close)

split = SimpleMovingAverage(timeperiod=14)
for start in range(0, len(close), 37):
    split.extend(close[start:start + 37])

# The first 13 bars are NaN, and NaN is not equal to NaN without equal_nan.
assert np.array_equal(whole.compute(), split.compute(), equal_nan=True)
```

The verification harness asserts this for all 393 indicators at chunk sizes 1,
10, and 1000 on every run. It also compares a 9,000-bar backfill followed by 1,000
live `append` calls with the reference: another library for 316 classes, a
function of NumPy for 12, and a formula of this repository for 65.

## Reading history

`compute()` returns the whole aligned series from a Rust-side cache. It does not
calculate again, but each call copies every bar so far. In a live loop that copy
grows with the history and with the number of outputs. For a million bars on one
computer, it took about 1 ms for `SimpleMovingAverage`, 7 ms for `BollingerBands` and
70 ms for `VolumeByTimeProfile` with 24 `buckets`.

```python
ema.append(float(close[-1]))
series = ema.compute()            # every value so far, including this bar
```

With [`keep_history`](#keep-only-the-newest-outputs) the copy has a fixed size.

The returned array is a snapshot; mutating it does not affect the indicator.
If you only need the latest number, `value` avoids the copy entirely.

`reset()` clears state and cached history in place, so you can reuse one object
across symbols or sessions. The history keeps its memory for the next series:
delete the object to give it back.

```python
for symbol, bars in feeds.items():
    ema.reset()
    ema.extend(bars)
    results[symbol] = ema.compute()
```

### Keep only the newest outputs

`keep_history=N` keeps the newest N outputs, so the memory of a live object stops
growing:

```python
live = ExponentialMovingAverage(timeperiod=20, keep_history=100)
live.extend(close)

full = ExponentialMovingAverage(timeperiod=20).extend(close)
assert np.array_equal(live.compute(), full.compute()[-100:])
assert live.value == full.value
assert len(live) == len(close)    # all bars, not only those with a stored output
```

- `compute()` gives the newest N outputs, or all of them while there are fewer bars.
  They are bit for bit those of an object without a limit, and so is `value`.
- `len()` counts all bars since the start or the last `reset()`.
- `reset()` keeps the limit and starts the count again.
- N is a whole number from 1 up, also one of NumPy. Zero, a negative number, `True`,
  `2.0` or a text raises a `ValueError`. A large N takes no memory in advance.
- Without the keyword, or with `None`, every output stays until `reset()`.

Every indicator of the [reference](INDICATORS.md) takes the keyword. `ActiveZoneList`,
the metrics and the pipelines do not, because they store no outputs.

## Cost

With the default parameters, one `append` from Python took 0.08 to 0.21 µs for
nine of ten classes, half of them below 0.12 µs. The slowest was
`RollingGrangerCausality` with 1.2 µs. This was measured on one computer with
Python 3.14, after 1,000 bars.

### What grows with the period

For most classes the time of a bar does not depend on the period: they keep a
running sum, a recurrence or a queue. `WeightedMovingAverage` took 0.18 µs with
a period of 50, 500 and 5,000. A few keep more, and grow so slowly that a period
of 500 costs about what 50 does.

These classes read their whole window again on each bar, so the time grows in
proportion to the period. `VolumeWeightedMovingAverage` took 0.25 µs with a period
of 50, 0.75 µs with 500 and 6.5 µs with 5,000.

| Kind | Classes |
|---|---|
| Averages and bands | `ArnaudLegouxMovingAverage`, `DoubleBollingerBands`, `HullMovingAverage`, `HurstChannel`, `LinearRegressionChannel`, `MovingAverageEnvelope`, `ProjectionBands`, `RollingVolumeWeightedAveragePrice`, `StandardErrorBands`, `VolumeWeightedMovingAverage` |
| Oscillators and cycles | `AwesomeOscillator` (`slow`), `CenterOfGravity`, `CommodityChannelIndex`, `EhlersStochastic`, `EmpiricalModeDecomposition`, `FractalDimension`, `Hurst` |
| Regression | `RollingLinearRegression`, `RollingLinearRegressionAngle`, `RollingLinearRegressionIntercept`, `RollingLinearRegressionSlope`, `RollingTimeSeriesForecast`, `RollingCoefficientOfDetermination` |
| Statistics | `RollingAutocorr`, `RollingAverageDeviation`, `RollingKendallRankCorrelation`, `RollingRank`, `RollingVarianceRatio`, `RollingZScore`, `TimeSeriesRank` |
| Pairs and spreads | `HedgeRatio`, `OrnsteinUhlenbeckHalfLife`, `RollingBetaNeutralSpread`, `RollSpread`, `SpreadZScore` |
| Performance ratios | `RollingAlpha`, `RollingAverageDrawdown`, `RollingCalmar`, `RollingGainLossRatio`, `RollingInformationRatio`, `RollingKellyCriterion`, `RollingOmegaRatio`, `RollingPainIndex`, `RollingProfitFactor`, `RollingRecoveryFactor`, `RollingSharpe`, `RollingSortino` |

These grow faster than the period, or with another parameter:

| Classes | What grows |
|---|---|
| `RollingValueAtRisk`, `RollingConditionalValueAtRisk`, `RollingMedianAbsoluteDeviation`, `MedianChannel` | They sort their window on each bar. `RollingValueAtRisk` took 1.3 µs with a period of 50 and 14 µs with 500. |
| `RollingSpearmanCorrelation` | With the square of the period: 3.4 µs with 50, 234 µs with 500. |
| `RollingCointegration`, `RollingGrangerCausality` | With the period and the number of lags. |
| `RollingLeadLagCrossCorrelation` | With the window times the number of lags that it compares. |
| `VariablePeriodMovingAverage` | With the number of periods from `min_period` to `max_period`: it keeps an average for each. |
| `FracDiff` | With the number of weights: a smaller `threshold` needs more. |
| `SessionVolumeLevels` | With up to the square of `bins`: with an `anchor` every 64 bars, 5 µs with 500 and about 600 µs with 5,000. With `bin_size`, with the number of bins in the value area. |
| `TimeOfDayReturnProfile`, `VolumeByTimeProfile`, `IntradayVolatilityProfile` | With `buckets`: every bar gives all of them. |

### Zone lists

Four classes keep zones, levels or bins without a limit by default. Their memory and
the time of a bar can grow with the series.

| Class | Keeps | Limit |
|---|---|---|
| `FairValueGap` | each gap until the price comes back to it | `max_zones`, by default none |
| `OrderBlock` | each block until the price has crossed it | none |
| `Liquidity` | each pool of two or more swings until the price reaches it, and each level with one swing until `reset()` | none |
| `SessionVolumeLevels` with `bin_size` | each bin that holds volume, until the next `anchor` | none: a wider `bin_size` gives fewer bins |

On prices that only rise, `append` of `FairValueGap` took 0.9 µs after 1,000 bars
and 155 µs after 100,000. With `max_zones=50` it took 0.5 µs after both. A new gap
then takes the place of the oldest, which has no mitigation event:

```python
from taflow import FairValueGap

gaps = FairValueGap(max_zones=50).extend(o, h, l, c)
```

In one session with prices that rose by 0.01 on each bar, `append` of
`SessionVolumeLevels(bin_size=0.01)` took 1 µs after 1,000 bars and 74 µs after
100,000. With `bins` in place of `bin_size` it keeps no more than that number of bins.

`reset()` empties all four. `ActiveZoneList` always has a limit, its `capacity`.

### Memory

A Python indicator keeps all its outputs for `compute()`. Each bar takes 8 bytes for
each output of numbers with a fraction, and 4 bytes for each output of integers,
such as the score of a candle:

| Class | Bytes for each bar | A million bars |
|---|---:|---:|
| `CandleDoji` | 4 | 4 MB |
| `SimpleMovingAverage` | 8 | 8 MB |
| `BollingerBands` | 24 | 24 MB |
| `VolumeByTimeProfile` with 24 `buckets` | 192 | 192 MB |

The buffer of an output grows by doubling, so it can have room for up to twice that.

With [`keep_history=N`](#keep-only-the-newest-outputs) the buffer holds at most 2 N
outputs, or N + 64 for an N below 64, however long the feed is. The oldest outputs
leave in blocks, so the time of a bar does not depend on N. During one `extend` the
buffer also holds the outputs of all its bars, and gives that memory back at the end:
for a long backfill, pass the series in parts to stay small.

The limit is for the outputs. These also grow, with or without it: the [zone
lists](#zone-lists), the working arrays below, and the metrics that [keep every
observation](METRIC_PIPELINE.md#performance-model).

Three classes also keep working arrays, as long as the longest series that one
`extend` was given: `StochasticRelativeStrengthIndex` one, `MoneyFlowIndex` and
`VariablePeriodMovingAverage` two. Each takes 8 bytes for each bar, and can have room
for up to twice that. `reset()` keeps them too.

The states of the [Rust crate](RUST.md) keep no outputs, but those three keep their
working arrays there too. In both languages most classes take no new memory for
their state in `append`. These do:

- `RollingSpearmanCorrelation`, `RollingGrangerCausality` and the four classes of the
  zone lists;
- the four that [sort their window](#what-grows-with-the-period), with a period of more
  than about 500;
- from Python also `DayOfWeekReturnProfile`, `TimeOfDayReturnProfile`,
  `VolumeByTimeProfile` and `IntradayVolatilityProfile`, on each bar.

### Bulk or bar by bar

Each call from Python has a cost of its own, which `append` pays for every bar. For
data that you already have, use `extend`: one call over the array, not a Python loop
of `append`.

If per-tick latency in Python matters more than anything, batch your ticks:
`extend` over a small array amortizes the boundary crossing across the bars in
it.

## Threading

`extend` releases the GIL, so independent indicators on separate threads compute in
parallel. Three classes hold it: `OpeningRange`, `PivotPoints` and
`TomDeMarkSequential`.

```python
from concurrent.futures import ThreadPoolExecutor

def run(symbol_bars):
    ind = SimpleMovingAverage(timeperiod=30)
    ind.extend(symbol_bars)
    return ind.compute()

with ThreadPoolExecutor(max_workers=4) as pool:
    results = list(pool.map(run, per_symbol_arrays))
```

Scalar `append` deliberately does **not** release the GIL — the call is far too
short for that to pay off. Give each thread its own indicator instances;
a single indicator is not safe to update from two threads at once.

## Related

- [Indicator reference](INDICATORS.md) — every class, input order, and
  constructor configuration.
- [Data in and out](DATA.md) — accepted input containers and output converters.
- [Pipelines](PIPELINES.md) — stream many indicators through one graph, each
  bar dispatched once.
