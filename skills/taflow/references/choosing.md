# Choose a class

## Common names

| Name | Class | `extend` takes | `compute` gives |
|---|---|---|---|
| SMA | `SimpleMovingAverage` | close | one array |
| EMA | `ExponentialMovingAverage` | close | one array |
| WMA | `WeightedMovingAverage` | close | one array |
| RSI | `RelativeStrengthIndex` | close | one array |
| MACD | `MovingAverageConvergenceDivergence` | close | macd, signal, histogram |
| BBANDS | `BollingerBands` | close | upper, middle, lower |
| ATR | `AverageTrueRange` | high, low, close | one array |
| ADX | `AverageDirectionalIndex` | high, low, close | one array |
| STOCH | `StochasticOscillator` | high, low, close | slow %K, slow %D |
| CCI | `CommodityChannelIndex` | high, low, close | one array |
| MFI | `MoneyFlowIndex` | high, low, close, volume | one array |
| OBV | `OnBalanceVolume` | close, volume | one array |
| SAR | `ParabolicSar` | high, low | one array |
| AROON | `Aroon` | high, low | down, up |

The table of
[all classes](https://github.com/kimnt93/taflow/blob/main/docs/INDICATORS.md) has the
TA-Lib name of 161 classes in its second column. A candle pattern begins with `Candle`:
`CDLDOJI` is `CandleDoji`.

## Similar classes

| Question | Take |
|---|---|
| VWAP that starts again with each session | `SessionVolumeWeightedAveragePrice` |
| VWAP of the last N bars | `RollingVolumeWeightedAveragePrice` |
| VWAP from an event on | `AnchoredVolumeWeightedAveragePrice` |
| the ratio for a whole backtest, one number | `SharpeRatio` of `taflow.metrics` |
| the same for the last N bars, one number for each bar | `RollingSharpe` of `taflow` |
| any average, chosen by a parameter | `MovingAverage`, with `MaType` |

```python
import inspect

import numpy as np

import taflow
import taflow.metrics
from taflow import MovingAverage
from taflow.ma_type import MaType

close = np.arange(1.0, 41.0)

print([n for n in taflow.indicators.__all__ if "VolumeWeightedAveragePrice" in n])
print([n for n in taflow.metrics.__all__ if "Sharpe" in n])
print(inspect.signature(MovingAverage))
average = MovingAverage(timeperiod=10, matype=MaType.EMA).extend(close)
```

## Definitions

A name can stand for more than one formula. taflow follows TA-Lib where TA-Lib has the
function. For 77 other classes,
[Definitions](https://github.com/kimnt93/taflow/blob/main/docs/DEFINITIONS.md) names the
published source and says where the class differs from it. Look there before you compare a
number with another program.

- Compare the parameters first. A default can differ between programs.
- An average such as the EMA depends on its first value. Two programs that start it in
  another way agree only after many bars.

If no class fits, say so. Do not take a class with a similar name.
