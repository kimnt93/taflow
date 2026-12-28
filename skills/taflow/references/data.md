# Data

`extend` takes a NumPy array, a list, a pandas or Polars series, or an Arrow array.
`compute()` gives NumPy. The oldest bar comes first.

```python
import numpy as np
import pandas as pd
from taflow import AverageTrueRange, BollingerBands

rng = np.random.default_rng(1)
close = 100 + rng.normal(0, 1, 300).cumsum()
frame = pd.DataFrame({"high": close + 1, "low": close - 1, "close": close})

frame["atr"] = AverageTrueRange(14).extend(frame["high"], frame["low"], frame["close"]).compute()
upper, middle, lower = BollingerBands(period=20).extend(frame["close"]).compute()
frame["upper"] = upper
```

- Pass a column, not the whole frame: a frame with several columns raises a `ValueError`.
- Sort by time and remove double bars first. taflow does not look at the index.
- All inputs of one call have the same length. If not, a `ValueError` comes and the object
  has not changed.
- A frame with several symbols needs one object for each symbol:

```python
parts = [frame.assign(symbol=s) for s in ("A", "B")]
table = pd.concat(parts, ignore_index=True)
table["atr"] = np.nan
for symbol, rows in table.groupby("symbol"):
    atr = AverageTrueRange(14).extend(rows["high"], rows["low"], rows["close"])
    table.loc[rows.index, "atr"] = atr.compute()
```

To give back another container: `ToPandas`, `ToPolars`, `ToArrow` and `ToList` of
`taflow.op`. pandas, Polars and Arrow are not part of the plain installation.

## Sessions

Some classes start again with each session. The signature of `extend` says how they learn
of it:

| Input | Is |
|---|---|
| `anchor` or `new_session` | a flag for each bar, true on the first bar of a session |
| `timestamp` | the time of each bar in nanoseconds since 1970, UTC; `utc_offset_minutes` moves the start of the day |

```python
from taflow import AnchoredVolumeWeightedAveragePrice, SessionVolumeWeightedAveragePrice
from taflow.op import SessionFlags

time = pd.date_range("2024-01-01", periods=len(frame), freq="h")
volume = np.ones(len(frame))
bars = frame["high"], frame["low"], frame["close"], volume

first = SessionFlags(time.normalize())      # True on the first bar of each day
assert first.sum() == 13
average, upper, lower = AnchoredVolumeWeightedAveragePrice().extend(*bars, first).compute()

nanoseconds = time.as_unit("ns")            # pandas 3 counts microseconds by default
session = SessionVolumeWeightedAveragePrice()
session.extend(frame["close"], *bars, nanoseconds)
assert np.allclose(session.compute(), average)
```

**A time in microseconds or milliseconds raises no error and gives wrong sessions.** Write
`.as_unit("ns")`, or `.dt.as_unit("ns")` for a column. Use the time zone of the exchange
before you cut the days.

[Data in and out](https://github.com/kimnt93/taflow/blob/main/docs/DATA.md) has the rest.
