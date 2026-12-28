# Data in and out

TAFlow computes on contiguous `float64`. You rarely have to think about that:
pass whatever container you already have, and it is converted once at the
boundary. This page covers every accepted input form, every output form, and
how to plug in a container TAFlow does not know about.

The docs check runs the examples on this page, except the adapter stub.

## Input: pass what you have

Every indicator accepts NumPy arrays, Python lists, pandas Series, Polars
Series, and Arrow arrays of numbers interchangeably. An input of booleans, such as
`anchor` or `condition`, takes all of these but an Arrow array: pass
`flags.to_numpy(zero_copy_only=False)`.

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

All five produce the identical `float64` NumPy array. Conversion happens once
per call — after that every bar is processed in Rust.

Polars and Arrow input needs `polars` and `pyarrow`. The extra `adapters` names both.
[Install taflow](../INSTALL.md#with-polars-and-arrow) has the command.

### Dataframes

A single-column dataframe is unambiguous and works directly. With more than
one column you must say which:

```python
from taflow.op import AdaptInput

frame = pd.DataFrame({"open": o, "high": h, "low": l, "close": c,
                      "volume": v})

SimpleMovingAverage(timeperiod=10).extend(AdaptInput(frame, column="close")).compute()
```

Passing a multi-column frame without `column=` raises
`ValueError: column is required when a dataframe has multiple columns` rather
than silently guessing.

In practice you will usually just hand over the columns, which needs no
adapter at all:

```python
from taflow import MoneyFlowIndex

mfi = MoneyFlowIndex(timeperiod=14).extend(
    frame["high"], frame["low"], frame["close"], frame["volume"]
).compute()
```

The same line works unchanged if `frame` is a Polars DataFrame.

### Timestamps

Nine classes also take a `timestamp` for each bar: `AverageDailyRange`,
`DayOfWeekReturnProfile`, `IntradayVolatilityProfile`, `OvernightGap`,
`OvernightIntradayReturn`, `SessionRange`, `SessionVolumeWeightedAveragePrice`,
`TimeOfDayReturnProfile`, and `VolumeByTimeProfile`.

**An integer is a number of nanoseconds since 1970-01-01 in UTC.** It has no unit of
its own, so convert seconds, milliseconds or microseconds yourself. A date brings its
unit along and is converted exactly, so the same instants give the same result in
every unit:

```python
from taflow import SessionRange

nanoseconds = 1_704_067_200_000_000_000 + np.arange(500) * 3_600_000_000_000
time = nanoseconds.view("datetime64[ns]")
expected = SessionRange().extend(o, h, l, c, v, nanoseconds).compute()
for same in (
    time.astype("datetime64[s]"),                                    # numpy
    pd.Series(time.astype("datetime64[ms]")).dt.tz_localize("UTC"),  # pandas
    pl.Series(time.astype("datetime64[us]")),                        # polars
    pa.array(time.astype("datetime64[us]")),                         # arrow
):
    result = SessionRange().extend(o, h, l, c, v, same).compute()
    np.testing.assert_array_equal(result, expected)
```

- `extend` takes `datetime64` columns of any unit from NumPy, pandas, Polars and Arrow,
  with or without a time zone, also a Polars `Date`, an Arrow `date32` or `date64`,
  and an Arrow dictionary of dates.
  A list can hold `datetime64`, `datetime`, `date` and pandas `Timestamp` values, each
  with a unit of its own.
- `append` takes one such value: `append(o, h, l, c, v, datetime(2024, 1, 2, 9, 30))`.
- A time with a time zone is the instant that it names. One without is read as UTC. The
  day of a session comes from `utc_offset_minutes` alone.
- A `timedelta64` is the time since 1970-01-01.

These raise a `ValueError` that names the reason, and the object stays as it was:

- a missing time: `NaT`, or a null or `None` among dates;
- a time outside 1677-09-21 to 2262-04-11, the range of nanoseconds in 64 bits;
- a part below a nanosecond, such as one picosecond;
- a `timedelta64` in years or months, which have no fixed length.

## Output: convert on the way out

`compute()` always returns NumPy. The `To*` helpers convert to whatever you
want to continue in:

```python
from taflow.op import ToNumpy, ToList, ToPandas, ToPolars, ToArrow

sma = SimpleMovingAverage(timeperiod=10).extend(close).compute()

ToNumpy(sma)                      # np.ndarray (identity, for symmetry)
ToList(sma)                       # list[float]
ToPandas(sma, name="sma_10")      # pandas Series
ToPolars(sma, name="sma_10")      # polars Series
ToArrow(sma)                      # pyarrow array
```

Attaching results back to a frame is the common case:

```python
frame["sma_10"] = SimpleMovingAverage(timeperiod=10).extend(frame["close"]).compute()
```

Multi-output indicators return a tuple, so unpack before converting:

```python
from taflow import BollingerBands

upper, middle, lower = BollingerBands(period=20).extend(close).compute()
frame["bb_upper"] = upper
```

## The generic gateway

`AdaptInput` and `AdaptOutput` are the general forms the `To*` helpers wrap:

```python
from taflow.op import AdaptInput, AdaptOutput

values = AdaptInput(frame, adapter="numpy", column="close")
series = AdaptOutput(sma, adapter="polars", name="sma_10")
```

Registered adapter names are `numpy`, `list`, `arrow`, and `polars` — the
`numpy` adapter is the one that understands pandas and Polars frames on the way
in. Register
your own container type once and it becomes available to both:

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

An adapter needs an `input(values, *, column=None)` and an `output(values)`;
both may be `staticmethod` or `classmethod`.

`AdaptInput` turns a column of dates into nanoseconds since 1970 as `float64`, whatever
the unit of the column is. `float64` rounds such a number by up to 128 nanoseconds: for
the input `timestamp` hand over the column itself, which is exact. A `NaT` becomes the
lowest number of 64 bits here, and a `timedelta64` stays its count in its own unit.

## Two extra helpers

`RollingApply` runs a custom reducer over a rolling window:

```python
from taflow.op import RollingApply

result = RollingApply(close, 20, lambda w: float(w.max() - w.min()))
```

`SessionFlags` turns session identifiers into the native boundary flags that
session-aware indicators consume. The first bar is true, and every bar with another
identifier than the one before:

```python
from taflow.op import SessionFlags
from taflow import Sessions

frame["date"] = pd.date_range("2024-01-01", periods=len(frame), freq="h").normalize()
flags = SessionFlags(frame["date"])
assert flags.sum() == frame["date"].nunique()
_, high, low = Sessions().extend(new_session=flags, high=frame["high"], low=frame["low"]).compute()
```

- An identifier is a number or a date. Dates can stand in a `datetime64` column of
  pandas, a date or datetime column of Polars, an Arrow array, or a NumPy
  `datetime64` array.
- `datetime.date` objects raise an error, in a list and in a pandas column such as
  `frame["time"].dt.date`: use `frame["time"].dt.normalize()`. Text that is not a
  number raises one too: use `pd.factorize(names)[0]`.
- Integers are compared exactly, also those above 2^53, but not in a list that also
  holds a `float`. Dates are compared exactly too, by their count in the unit of the
  column. In a list of `datetime64` with different units, equal times are one session.
  Other numbers are compared as `float64`.
- A missing number (`None`, NaN or a null) differs from every other identifier, also
  from another missing one. Missing dates that follow each other count as one
  identifier: `NaT`, and a null in a date column of Polars or an Arrow array.
- Integers beside a missing one are exact in a list, a NumPy array, an Arrow array, and
  a pandas or Polars column of 64-bit integers. A pandas category with a missing one is
  compared as `float64`, where 10^18 and 10^18 + 1 are equal.

## Cost

Conversion is one pass over the data and one allocation, per call — not per
bar. It is invisible on a 100k-bar `extend` and only worth thinking about if
you call `extend` with very small chunks in a tight loop. In that case,
convert once yourself to a `float64` NumPy array and pass that.

`compute()` copies the cached history into a fresh array on every call, so treat it as
a snapshot: mutating the returned array does not affect the indicator.

## Related

- [Indicator reference](INDICATORS.md) — every class, its input order, and its
  constructor configuration.
- [Streaming](STREAMING.md) — live updates and the chunk-invariance contract.
- [Pipelines](PIPELINES.md) — computing many indicators in one pass.
