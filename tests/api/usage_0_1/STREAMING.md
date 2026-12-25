The examples of `docs/STREAMING.md` at `250740e`, version 0.1.2.

```python
from taflow import ExponentialMovingAverage

ema = ExponentialMovingAverage(timeperiod=20)

ema.extend(history)        # backfill a whole array
ema.append(next_close)     # O(1) update for one new bar

ema.value                  # latest value, or None during warm-up
ema.compute()              # the full aligned series, from cache
len(ema)                   # bars consumed so far
ema.reset()                # clear state and history, in place
```

```python
from taflow import AverageTrueRange

atr = AverageTrueRange(timeperiod=14)
atr.extend(high_history, low_history, close_history)
atr.append(high_tick, low_tick, close_tick)
```

```python
sma = SimpleMovingAverage(timeperiod=30)
sma.extend(close)                 # 500 bars


out = sma.compute()
len(out)                          # 500 — same length as the input
np.isnan(out[:29]).all()          # True  — warm-up
np.isnan(out[29])                 # False — first real value
```

```python
ema = ExponentialMovingAverage(timeperiod=20)
ema.extend(history)                       # thousands of bars, one call

for tick in live_feed():                  # then one bar at a time, forever
    ema.append(tick.close)
    if ema.value is not None and ema.value > tick.close:
        ...
```

```python
whole = SimpleMovingAverage(timeperiod=14); whole.extend(close)

split = SimpleMovingAverage(timeperiod=14)
for start in range(0, len(close), 37):
    split.extend(close[start:start + 37])

(whole.compute() == split.compute()).all()     # True, bitwise
```

```python
ema.append(float(close[-1]))
series = ema.compute()            # every value so far, including this bar
```

```python
for symbol, bars in feeds.items():
    ema.reset()
    ema.extend(bars)
    results[symbol] = ema.compute()
```

```python
from concurrent.futures import ThreadPoolExecutor

def run(symbol_bars):
    ind = SimpleMovingAverage(timeperiod=30)
    ind.extend(symbol_bars)
    return ind.compute()

with ThreadPoolExecutor(max_workers=4) as pool:
    results = list(pool.map(run, per_symbol_arrays))
```
