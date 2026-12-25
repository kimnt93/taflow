The examples of `docs/DATA.md` at `250740e`, version 0.1.2.

The block marked `ignore` does not run on 0.1.2 either.

```python
import numpy as np, pandas as pd, polars as pl, pyarrow as pa
from taflow import SimpleMovingAverage

close = np.cumsum(np.random.default_rng(0).normal(0, 1, 500)) + 100.0

SimpleMovingAverage(timeperiod=10).extend(close).compute()                    # numpy
SimpleMovingAverage(timeperiod=10).extend(close.tolist()).compute()           # list
SimpleMovingAverage(timeperiod=10).extend(pd.Series(close)).compute()         # pandas
SimpleMovingAverage(timeperiod=10).extend(pl.Series("close", close)).compute()# polars
SimpleMovingAverage(timeperiod=10).extend(pa.array(close)).compute()          # arrow
```

```python
from taflow.op import AdaptInput

frame = pd.DataFrame({"open": o, "high": h, "low": l, "close": c,
                      "volume": v})

SimpleMovingAverage(timeperiod=10).extend(AdaptInput(frame, column="close")).compute()
```

```python
from taflow import MoneyFlowIndex

mfi = MoneyFlowIndex(timeperiod=14).extend(
    frame["high"], frame["low"], frame["close"], frame["volume"]
).compute()
```

```python
from taflow.op import ToNumpy, ToList, ToPandas, ToPolars, ToArrow

sma = SimpleMovingAverage(timeperiod=10).extend(close).compute()

ToNumpy(sma)                      # np.ndarray (identity, for symmetry)
ToList(sma)                       # list[float]
ToPandas(sma, name="sma_10")      # pandas Series
ToPolars(sma, name="sma_10")      # polars Series
ToArrow(sma)                      # pyarrow array
```

```python
frame["sma_10"] = SimpleMovingAverage(timeperiod=10).extend(frame["close"]).compute()
```

```python
from taflow import BollingerBands

upper, middle, lower = BollingerBands(period=20).extend(close).compute()
frame["bb_upper"] = upper
```

```python
from taflow.op import AdaptInput, AdaptOutput

values = AdaptInput(frame, adapter="numpy", column="close")
series = AdaptOutput(sma, adapter="polars", name="sma_10")
```

```python
from taflow.op import TAAdapterGateway

class MyAdapter:
    @staticmethod
    def input(values, *, column=None):
        return np.asarray(values, dtype=np.float64)

    @staticmethod
    def output(values):
        return MyContainer(values)

TAAdapterGateway.register("mine", MyAdapter)
AdaptInput(my_container, adapter="mine")
```

```python
from taflow.op import RollingApply

result = RollingApply(close, 20, lambda w: float(w.max() - w.min()))
```

```python,ignore
from taflow.op import SessionFlags
from taflow import Sessions

flags = SessionFlags(frame["date"])
high, low = Sessions().extend(new_session=flags, high=frame["high"], low=frame["low"]).compute()
```
