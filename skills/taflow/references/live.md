# Live bars

One object does the history and the live bars. The result is the same to the last bit,
whether the bars come in one call, in parts or one by one.

```python
import numpy as np
from taflow import ExponentialMovingAverage

rng = np.random.default_rng(1)
close = 100 + rng.normal(0, 1, 500).cumsum()

whole = ExponentialMovingAverage(timeperiod=20).extend(close)

live = ExponentialMovingAverage(timeperiod=20, keep_history=100)
live.extend(close[:400])            # the history, once
for price in close[400:]:           # then each closed bar, once
    live.append(price)
    if live.value is not None:      # None during the warm-up
        signal = price > live.value

assert live.value == whole.value
assert len(live) == 500
assert np.array_equal(live.compute(), whole.compute()[-100:])
```

## Rules

- `append` a bar when it is closed. There is no way to take a bar back or to change it, and
  an object cannot be copied or pickled.
- After a restart of the program, make the object again and `extend` with the history.
- When you connect again after a break, `append` only the bars that are missing. If you do
  not know which, call `reset()` and `extend` with the history.
- For data that you already have, use `extend`, not a loop of `append`.

## Memory

An object keeps every output for `compute()`: 8 bytes for each bar and output.
`keep_history=N` keeps the newest N. `value` and `len()` stay the same. All indicators
take this keyword; the metrics and the pipelines do not, because they store no outputs.

`FairValueGap`, `OrderBlock`, `Liquidity`, and `SessionVolumeLevels` with `bin_size` also
keep zones, levels or bins that `keep_history` does not limit. `FairValueGap` has
`max_zones` for that.

## Many symbols

Make one object for each symbol and each configuration:

```python
symbols = ["A", "B"]
averages = {s: ExponentialMovingAverage(timeperiod=20, keep_history=1) for s in symbols}


def on_bar(symbol, price):
    return averages[symbol].append(price).value


assert on_bar("A", 100.0) is None
assert len(averages["B"]) == 0
```

`extend` lets other threads run, so each thread can work on its own objects. Do not use one
object from two threads at once.

[Streaming](https://github.com/kimnt93/taflow/blob/main/docs/STREAMING.md) says what a
bar costs and which classes need more time with a longer period.
