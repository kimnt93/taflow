# Pipelines

Use a `TAPipeline` when several results share an indicator, when one indicator feeds
another, or when one object must take a live bar for all of them. For one indicator on one
array, use the class: it is faster.

```python
import numpy as np
from taflow import AverageTrueRange, BollingerBands, SimpleMovingAverage
from taflow.op import TAPipeline

rng = np.random.default_rng(1)
close = 100 + rng.normal(0, 1, 300).cumsum()
high, low = close + 1, close - 1

pipe = TAPipeline()
h, l, c = pipe.source("high"), pipe.source("low"), pipe.source("close")

atr = pipe.indicator("atr", AverageTrueRange(timeperiod=14), h, l, c)
bands = pipe.indicator("bands", BollingerBands(period=20), c)
smooth = pipe.indicator("smooth", SimpleMovingAverage(timeperiod=5), atr, skip_nan=True)

pipe.output("smooth_atr", smooth)
pipe.output("width", pipe.expression("width", (bands[0] - bands[2]) / bands[1]))

history = pipe.extend({"high": high, "low": low, "close": close})    # a dict of arrays
assert len(history["width"]) == 300
bar = pipe.append({"high": 101.0, "low": 99.0, "close": 100.0})      # a dict of numbers
assert set(bar) == {"smooth_atr", "width"}
```

## What goes wrong

- **No `skip_nan=True`** on an indicator that takes the output of another one. The warm-up
  of the first is NaN, and many averages stay NaN after it: the output is NaN on every bar.
- **A node with several outputs** as it is. Pick one: `bands[0]`. The order is that of
  `compute()`.
- **One object in two nodes.** It takes each bar twice, and no error comes. Give each node a
  new object.
- **A node without an output.** The pipeline does not feed it. Name it with `pipe.output`,
  or use it in a node that has an output.
- **An error in the middle of a bar** can leave some nodes one bar ahead. Call `reset()`
  and feed the history again. A missing field is refused before that.

In the live bar, a value of the warm-up is NaN here, not `None`.

A long feed: give each indicator `keep_history=1`. The pipeline does not need its history.

[Pipelines](https://github.com/kimnt93/taflow/blob/main/docs/PIPELINES.md) has the
rules for expressions, your own nodes and errors. For metrics there is `MetricPipeline`:
see [metrics.md](metrics.md).
