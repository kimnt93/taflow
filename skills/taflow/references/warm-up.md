# Warm-up, None and NaN

| | During the warm-up |
|---|---|
| `value` | `None` |
| `compute()`, numbers with a fraction (`float64`) | NaN |
| `compute()`, whole numbers (`int32`) | 0 |

The output has one number for each bar of the input, so the positions are the same.

```python
import numpy as np
from taflow import CandleDoji, SimpleMovingAverage

average = SimpleMovingAverage(timeperiod=3)
assert average.extend([1.0, 2.0]).value is None
assert average.append(3.0).value == 2.0
assert np.isnan(average.compute()[:2]).all()

doji = CandleDoji().extend([1.0] * 5, [2.0] * 5, [0.0] * 5, [1.0] * 5)
assert doji.compute().dtype == np.int32
assert doji.compute().tolist() == [0, 0, 0, 0, 0]
assert doji.value is None
```

All five bars are warm-up here: a 0 of an `int32` output can mean "no pattern" or "not
enough bars". `value is None` tells them apart. The `int32` outputs are those of the candle
patterns and of `HilbertTransformTrendMode`, and one or two outputs of `OpeningRange`,
`ParabolicMovingAverageStop`, `PremiumDiscount` and `TomDeMarkSequential`.

## Several outputs

`value` is a tuple. When one output starts before another, the tuple has NaN in it:
`KlingerVolumeOscillator` gives `(oscillator, nan)` until its signal line starts.

## NaN in the data

Many running averages stay NaN after one NaN in the input, also when the next bars are
good:

```python
broken = SimpleMovingAverage(timeperiod=2).extend([1.0, 2.0, np.nan, 3.0, 4.0, 5.0])
assert np.isnan(broken.compute()[2:]).all()
```

- Remove or fill missing bars before `extend`. Fill only with older values: a later value
  is look-ahead.
- In a live loop, do not `append` a NaN.
- After a NaN, call `reset()` and `extend` with clean data.
- To feed one indicator with another, use `skip_nan=True` of a
  [pipeline](pipelines.md): the warm-up of the first is NaN for the second.

Some classes give `None` again after the warm-up. `ZigZag` does on each bar that confirms
no swing. [Streaming](https://github.com/kimnt93/taflow/blob/main/docs/STREAMING.md#none-after-the-warm-up)
lists them. So test for `None` on every bar, not only at the start.

## Enough history

Load more bars than the period. The first value of an average such as the EMA or the RSI
depends on where the series starts. This fades with more bars.
