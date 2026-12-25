The examples of `docs/PIPELINES.md` at `250740e`, version 0.1.2.

```python
from taflow.op import TAPipeline
```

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

```python
spread   = fast - slow
upper    = fast + 2.0 * atr
inverted = -spread
ratio    = 100.0 / atr          # scalar on the left works too
```

```python
ema      = pipe.indicator("ema", ExponentialMovingAverage(timeperiod=5), close_s)
smoothed = pipe.indicator("smoothed", SimpleMovingAverage(timeperiod=7), ema)
```

```python
result = pipe.extend({"high": high, "low": low, "close": close})
result["macd"]          # np.ndarray, same length as the input
```

```python
tick = pipe.append({"high": 101.2, "low": 99.8, "close": 100.5})
tick["macd"]            # float for this bar
```

```python
pipe.outputs        # tuple of registered output names
pipe.reset()        # reset every stateful node reachable from the outputs
```

```python
used   = pipe.indicator("used", SimpleMovingAverage(timeperiod=5), close_s)
unused = pipe.indicator("unused", SimpleMovingAverage(timeperiod=5), close_s)
pipe.output("used", used)

pipe.extend({"high": high, "low": low, "close": close})
# `used` has consumed every bar; `unused` has consumed none.
```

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
