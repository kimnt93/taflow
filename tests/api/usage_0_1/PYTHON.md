The examples of `docs/PYTHON.md` at `250740e`, version 0.1.2.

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

```python
values = ExponentialMovingAverage(timeperiod=20).extend(close).compute()
```

```python
from taflow import AverageTrueRange, Aroon

atr = AverageTrueRange(timeperiod=14).extend(high, low, close)
atr.append(float(high[-1]), float(low[-1]), float(close[-1]))

down, up = Aroon(timeperiod=14).extend(high, low).compute()
```

```python
import numpy as np
import pandas as pd
from taflow import SimpleMovingAverage

close_array = np.asarray(close, dtype=np.float64)
close_series = pd.Series(close_array)

from_array = SimpleMovingAverage(timeperiod=10).extend(close_array).compute()
from_series = SimpleMovingAverage(timeperiod=10).extend(close_series).compute()
```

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
