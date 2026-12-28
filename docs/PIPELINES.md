# Pipelines

A pipeline is a **causal dependency graph** over indicators and expressions.
You describe what you want computed; the graph dispatches each bar through
every node that an output needs exactly once, keeps stateful nodes alive between
bars, and returns aligned outputs.

Two properties make it worth using over calling indicators directly:

1. **Each node is evaluated once per bar**, no matter how many outputs depend
   on it. Two outputs sharing an EMA cost one EMA update, not two.
2. **It streams.** The same graph serves a historical backfill (`extend`) and
   a live feed (`append`), with identical results.

Everything here is covered by [`tests/test_pipeline.py`](../tests/test_pipeline.py).

## Import

```python
from taflow.op import TAPipeline
```

`taflow.op` is the short alias for `taflow.executions`; both export the same
objects. Indicator classes are **not** in this namespace — import those from
`taflow`.

## Building a graph

Four calls and `node[i]` build any graph.

| Call | Purpose |
|---|---|
| `pipe.source(field)` | Declares an input column. Memoized: calling it twice with the same name returns the same node. |
| `pipe.indicator(name, state, *inputs, skip_nan=False)` | A stateful node. `state` is any object with `append(*values)`: every class of the [indicator reference](INDICATORS.md) qualifies. [`skip_nan=True`](#chaining-indicators) keeps NaN away from it. |
| `node[i]` | [One output](#one-output-of-a-tuple-node) of a node that gives a tuple, such as `BollingerBands`. |
| `pipe.expression(name, expr)` | A derived node built from arithmetic on other nodes. |
| `pipe.output(name, node)` | Exposes a node under a result name. |

```python
from taflow.op import TAPipeline
from taflow import ExponentialMovingAverage, AverageTrueRange

pipe = TAPipeline()

# Node handles are named apart from the data arrays so the two never collide.
high_s, low_s, close_s = pipe.source("high"), pipe.source("low"), pipe.source("close")

fast = pipe.indicator("fast", ExponentialMovingAverage(timeperiod=12), close_s)
slow = pipe.indicator("slow", ExponentialMovingAverage(timeperiod=26), close_s)
atr  = pipe.indicator("atr",  AverageTrueRange(timeperiod=14), high_s, low_s, close_s)

pipe.output("macd", pipe.expression("macd", fast - slow))
pipe.output("normalized", pipe.expression("normalized", (fast - slow) / atr))
pipe.output("atr", atr)
```

`fast` and `slow` each feed two outputs, and `atr` feeds two — but every bar
steps each of them exactly once.

### Expressions

Nodes support `+`, `-`, `*`, `/`, unary `-`, and the reflected forms, against
other nodes or plain numbers:

```python
spread   = fast - slow
upper    = fast + 2.0 * atr
inverted = -spread
ratio    = 100.0 / atr          # scalar on the left works too
```

Expressions are lazy: they are evaluated per bar during dispatch, in
dependency order, from already-computed values. They hold no state. A division
by zero gives `NaN`.

### One output of a tuple node

Some indicators give several numbers for each bar: `BollingerBands` gives the
tuple (upper, middle, lower). `node[i]` picks one of them, and is a node like any
other, so it can be an output, an operand and an input:

```python
bands = pipe.indicator("bands", BollingerBands(period=20), close_s)

pipe.output("upper", bands[0])
pipe.output("width", pipe.expression("width", (bands[0] - bands[2]) / bands[1]))
```

- `bands` still steps once for each bar, however many outputs of it you pick.
- A pick is `NaN` through warm-up, and where the tuple holds `None`.
- The order of the outputs is that of `value` and `compute()` of the class. A
  negative `i` counts from the end.
- An `i` that is no int raises `TypeError` when you write `node[i]`. For a TAFlow
  indicator so does `node[i]` on a class that gives one number, and an `i` out of
  range raises `IndexError`. For your own state, and for the result of an
  arithmetic expression, only a value can tell: these two errors come from
  `append` or `extend`, after nodes have taken the bar.
- `append` gives the whole tuple when the raw node is an output. An array of
  `extend` holds one number for each bar, so a raw tuple node is a `ValueError`
  there, which names the output. For a TAFlow indicator it comes before the first
  bar; for your own state, with the first tuple.
- Pick before you calculate. Arithmetic on the raw node is that of a Python tuple:
  `bands * 2` is a tuple of six numbers, not two times each band.

### Chaining indicators

An indicator can consume another indicator's output directly. Write
`skip_nan=True` when that input warms up:

```python
ema      = pipe.indicator("ema", ExponentialMovingAverage(timeperiod=5), close_s)
smoothed = pipe.indicator(
    "smoothed", SimpleMovingAverage(timeperiod=7), ema, skip_nan=True
)
pipe.output("smoothed", smoothed)
```

With `skip_nan=True` a bar on which any input is `NaN` does not step the state,
and the node gives `NaN` for that bar. So `smoothed` is `NaN` on the first
4 + 6 bars and gives a number from then on: to the last bit what
`SimpleMovingAverage` gives when it is fed only the warm values of `ema`.

- It skips every `NaN` input, also one of your data in the middle of the series. A
  window of 7 then holds the last 7 bars that were not skipped.
- Infinity is not `NaN`, and neither is a tuple that holds one: pick with
  `node[i]`.

**The default feeds `NaN` to the state like any other value**, and many states
never recover from it. A running sum does `sum += new - old`, so once it is `NaN`
it stays `NaN`; the recurrence of an exponential average is no better. Without
`skip_nan=True`, `smoothed` above is `NaN` on every bar.

Of the 162 indicator classes with one input, these 46 never gave a number again
after 40 leading `NaN`, or after one `NaN` in the middle of the series:

<!-- tests/test_pipeline.py compares this list with the classes. -->
`AbsolutePriceOscillator`, `BollingerBands`, `CumulativeProduct`,
`CumulativeSum`, `DecayLinear`, `Decycler`, `DecyclerOscillator`,
`DetrendedPriceOscillator`, `DoubleExponentialMovingAverage`,
`ExponentialMovingAverage`, `ExponentiallyWeightedStandardDeviation`,
`ExponentiallyWeightedSum`, `ExponentiallyWeightedVariance`,
`HilbertTransformDominantCyclePeriod`, `HilbertTransformDominantCyclePhase`,
`HilbertTransformPhasor`, `HilbertTransformSineWave`, `InstantaneousTrendline`,
`JurikMovingAverage`, `KaufmanAdaptiveMovingAverage`, `KnowSureThing`,
`MesaAdaptiveMovingAverage`, `MovingAverage`,
`MovingAverageConvergenceDivergence`,
`MovingAverageConvergenceDivergenceExtended`,
`MovingAverageConvergenceDivergenceFixed`, `PercentagePriceOscillator`,
`RelativeStrengthIndex`, `RollingStandardDeviation`, `RollingSum`,
`RollingVariance`, `RoofingFilter`, `SchaffTrendCycle`, `SimpleMovingAverage`,
`StochasticRelativeStrengthIndex`, `SuperSmoother`, `TriangularMovingAverage`,
`TripleExponentialAverage`, `TripleExponentialMovingAverage`,
`TripleExponentialRateOfChange`, `TrueStrengthIndex`, `UlcerIndex`,
`VariableIndexDynamicAverage`, `VolumeOscillator`, `WeightedMovingAverage`,
`ZeroLagExponentialMovingAverage`.

The other 116 gave numbers again. These need not be the numbers of a state that
never saw the `NaN`; with `skip_nan=True` they are.

## Running a graph

### Whole columns

```python
result = pipe.extend({"high": high, "low": low, "close": close})
result["macd"]          # np.ndarray, same length as the input
```

Every registered output comes back as a `float64` array the same length as the
input, `NaN` through warm-up. The input columns are converted to `float64` too,
and all of them must be numeric and the same length, also one that no output
needs — a mismatch raises `ValueError`. Without a column, or with columns of
length zero, every output is an empty array.

A column of integers, `datetime64` or `timedelta64` that `float64` would round is not
converted: its values reach the nodes as exact Python integers. A date is its count in
the unit of the column. So the session ids 10^18 and 10^18 + 1 stay two sessions, and
the expression `session - 10**18` gives 0 and 1.

Only the input `timestamp` of a TAFlow indicator reads a date as a time: it gets the
[exact nanoseconds](DATA.md#timestamps), so the unit of the column does not matter.
Every other reader of the same column still gets the count:

```python
from taflow import SessionVolumeWeightedAveragePrice

seconds = np.arange(500).astype("datetime64[h]").astype("datetime64[s]")
daily = TAPipeline()
fields = [daily.source(name) for name in ("open", "high", "low", "close", "volume")]
time = daily.source("time")
vwap = SessionVolumeWeightedAveragePrice()
daily.output("vwap", daily.indicator("vwap", vwap, *fields, time))
daily.output("seconds", time)
rows = {"open": close, "high": high, "low": low, "close": close, "volume": volume}
result = daily.extend({**rows, "time": seconds})
result["seconds"][1]        # 3600.0
```

- The source must be the input itself. An expression such as `time + 0` gives a plain
  number, and a number for `timestamp` is a count of nanoseconds. That is right for a
  column in nanoseconds only: with seconds, write `time * 10**9`.
- A column that is no number elsewhere, such as pandas dates with a time zone, works
  as long as nothing but a `timestamp` reads it. A function of your own can read every
  field of the row, so it counts as a reader.
- A missing or refused time raises before the first bar. With `skip_nan=True` a bar
  without a time is skipped.
- `append` takes a `datetime64`, a `datetime` or a pandas `Timestamp` in the row and
  gives the same as `extend`.

### One bar at a time

```python
tick = pipe.append({"high": 101.2, "low": 99.8, "close": 100.5})
tick["macd"]            # float for this bar
```

`append` takes a mapping with a value for every field that an output needs and
returns a dict of the current output values. A source that no output needs may be
missing. This is the live path: the time for a bar does not grow with the history
the graph has seen, unless a node keeps [zones or bins without a
limit](STREAMING.md#zone-lists).

The graph stores no outputs, but each indicator in it does. For a feed that never
ends, give them `keep_history`. The outputs of the graph stay the same:

```python
live = TAPipeline()
fast = live.indicator(
    "fast", SimpleMovingAverage(timeperiod=5, keep_history=1), live.source("close")
)
live.output("fast", fast)
history = live.extend({"close": close})     # as long as the input
tick = live.append({"close": 100.5})
```

`extend` is a loop of `append` over the columns — verified bitwise — so you can
backfill with `extend` and then continue with `append` and get the same numbers you
would have had feeding every bar individually. This holds for a large integer too,
such as a timestamp in nanoseconds: both pass it on exactly.

### What a refused bar leaves behind

**A bar with a missing field is refused whole.** `append` reads every field that
an output needs before the first state steps, so the `KeyError` leaves the graph as
it was: send the complete bar and go on. In `extend` a missing column is found the
same way, before the first bar.

**Any other error can leave a bar half taken.** It comes from a node, when the
nodes before it have already stepped:

- a state refuses its value. The TAFlow indicators take every float, `NaN` and
  infinity included, and refuse `None` and text that is no number. There are two
  exceptions: the input `timestamp` also refuses `NaN`, infinity, a number that
  does not fit in 64 bits and [some dates](DATA.md#timestamps), and a yes-or-no input, such as `anchor`, takes the
  truth value of anything;
- your own state or function raises, also for a field that only your function
  reads from the row: the graph cannot know of it;
- an operand does not fit the arithmetic, such as a tuple times `2.0`;
- `node[i]` or `extend` meets an unexpected tuple or number of your own state.

`extend` keeps the bars before the refused one, and returns nothing. After such an
error call `reset()` and replay, or build the graph again.

### Inspecting and resetting

```python
pipe.outputs        # tuple of registered output names
pipe.reset()        # reset every indicator node made by this pipeline
```

After `reset()`, replaying the same data reproduces the first run exactly. It
resets the nodes that no output needs as well. It does not reset a state without a
`reset` method, nor a node of another pipeline that this graph uses.

## Evaluate-once: how it works, and why it matters

A stateful node stepped twice in one bar would advance its indicator twice and
silently corrupt every subsequent value. The graph prevents this by giving each
node one place in the order of a bar:

- The first `append` after a new output walks the graph from the outputs, visits
  each node once, and puts the nodes in an order in which every node comes after
  its operands. Later bars use the same order, without a walk.
- A bar is one list of values: first the fields, then the result of each node in
  that order. An expression and a state take their operands from the list, so
  every user of `fast` reads the one value of this bar.
- An expression of your own, `TAExpr(function, deps)`, comes after its `deps`, and
  its function gets the row itself.

This is asserted by counting steps in `tests/test_pipeline.py`, on random graphs
too, not just assumed: one node feeding four outputs (including an expression that
references it twice) receives exactly one `append` per bar, and chained
indicators each receive exactly one.

## Gotcha: unreachable nodes are never stepped

The graph is **demand-driven from the registered outputs**. An indicator you
create but never wire to an output — directly or as a dependency of one — is
never stepped and stays at bar zero:

```python
used   = pipe.indicator("used", SimpleMovingAverage(timeperiod=5), close_s)
unused = pipe.indicator("unused", SimpleMovingAverage(timeperiod=5), close_s)
pipe.output("used", used)

pipe.extend({"high": high, "low": low, "close": close})
# `used` has consumed every bar; `unused` has consumed none.
```

If a node's state has to track the feed — because you read `state.value`
yourself, or you plan to attach it as an output later — register it as an
output. An output you ignore costs the steps of its nodes, and one array in
`extend`.

## When a pipeline is the right tool

**Use one when** several outputs share sub-computations, when you want one
object to drive from a live feed, or when you want indicator outputs combined
arithmetically without materializing intermediates.

**Skip it when** you need a single indicator over a single array — the class
API is more direct and its bulk path is a compiled Rust kernel, whereas the
pipeline dispatches per bar in Python. A pipeline's advantage is *sharing* and
*streaming*, not raw bulk throughput: for one indicator over one array,
`SimpleMovingAverage(timeperiod=30).extend(close).compute()` is faster.

## Custom nodes

`pipe.indicator` accepts anything exposing `append(*values)`, optionally
`value` and `reset()`. That covers every class of the indicator reference, and
lets you drop in your own state:

```python
class RunningPeak:
    def __init__(self):
        self.value = float("-inf")

    def append(self, x):
        self.value = max(self.value, x)
        return self

    def reset(self):
        self.value = float("-inf")

peak = pipe.indicator("peak", RunningPeak(), close_s)
```

If `append` returns the state object itself (the fluent style TAFlow
indicators use), the graph reads the result from `.value`; if it returns
anything else, that is the result. `None` becomes `NaN`. A tuple or a list is a
result with several outputs, for `node[i]`.

## Related

- [Indicator reference](INDICATORS.md) — all 393 classes, parameters, and
  ``extend`` input order.
- Converters (`AdaptInput`, `ToNumpy`, `ToPandas`, `ToPolars`, `ToArrow`,
  `ToList`) live in the same `taflow.op` namespace; see
  [Data input/output](DATA.md).
