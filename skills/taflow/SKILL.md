---
name: taflow
description: >-
  Calculate technical indicators and backtest metrics with the taflow package, in Python
  or Rust. Use when the task needs RSI, MACD, ATR, Bollinger Bands, VWAP, a moving average,
  a candle pattern or another technical indicator; the Sharpe ratio, the maximum drawdown,
  the win rate or another metric of a strategy or a backtest; indicators that continue on
  live bars or ticks; a replacement for TA-Lib or pandas-ta; or when code imports taflow.
---

# taflow

taflow has 393 indicator classes and 57 metric classes. The calculation is in Rust; Python and
Rust use the same classes. Look first whether it is installed:

```bash
python -c "import taflow; print(taflow.__version__)"
```

If taflow is missing or old, follow
[Install and upgrade](https://github.com/kimnt93/taflow/blob/main/INSTALL.md). It gives the package and
this skill from the same release. When they differ, trust the signatures of the installed package
over this text. The links lead to the newest `main`; the documents of a release stand at its tag, a
`v` and the version.

## Find the class

Do not guess a class name or the order of its inputs. Ask the package:

```python
import inspect
import re

import taflow


def find(text):
    """Return the indicators with this text in their name or this word in their docstring."""
    name = text.replace(" ", "").lower()
    word = re.compile(rf"\b{re.escape(text)}\b", re.I)
    return [
        n
        for n in taflow.indicators.__all__
        if name in n.lower() or word.search(getattr(taflow, n).__doc__ or "")
    ]


print(find("BBANDS"))
print(inspect.signature(taflow.BollingerBands))         # the configuration
print(inspect.signature(taflow.BollingerBands.extend))  # the inputs, in order
print(taflow.BollingerBands.__doc__)                    # the outputs, in order
```

Names are full words: `RelativeStrengthIndex`, not `RSI`.
[references/choosing.md](references/choosing.md) has the common short names.

## Use an indicator

```python
import numpy as np
from taflow import AverageTrueRange, BollingerBands

rng = np.random.default_rng(1)
close = 100 + rng.normal(0, 1, 300).cumsum()
high, low = close + 1, close - 1

atr = AverageTrueRange(timeperiod=14)   # configuration only
atr.extend(high, low, close)            # the history, in one call
series = atr.compute()                  # one value for each bar
assert len(series) == len(close)

atr.append(101.0, 99.0, 100.0)          # one new bar
latest = atr.value                      # a float, or None during the warm-up

upper, middle, lower = BollingerBands(period=20).extend(close).compute()
```

The order is always: make the object, `extend` with the history, then `append` each new
bar. `reset()` empties it for another series. `len()` counts the bars.

## Use a metric

```python
from taflow.metrics import MaximumDrawdown, SharpeRatio, WinRate

returns = [0.01, -0.004, 0.006, 0.002]
sharpe = SharpeRatio(periods_per_year=252.0).from_returns(returns)
print(sharpe.value)

drawdown = MaximumDrawdown().from_equity([100.0, 110.0, 99.0, 120.0]).value   # about -0.1
win_rate = WinRate().from_trades([5.0, -2.0, 3.0]).value                      # 2 of 3
```

A metric must know what its numbers are: choose one `from_...` method first.
[references/metrics.md](references/metrics.md) says which.

## What goes wrong

1. **Data in the constructor.** `SimpleMovingAverage(close)` raises a `TypeError`. The
   constructor takes only the configuration; `extend` takes the data.
2. **The result of `extend` or `append`.** Both return the object, not numbers. Read
   `.value` or call `.compute()`.
3. **The order of the inputs.** It is that of the signature, mostly high, low, close,
   volume. A swapped pair of the same length gives wrong numbers and no error.
4. **The order of the outputs.** `Aroon` gives `(down, up)`. Read the docstring before
   you unpack.
5. **The defaults.** `SimpleMovingAverage()` has 30 bars and `BollingerBands()` 5, as in
   TA-Lib. Write the period.
6. **Warm-up.** `value` is `None`, and `compute()` has NaN there. Test `value is not None`,
   not `if value`: 0.0 is a value. Integer outputs, such as those of the candle patterns,
   have 0 in the warm-up, not NaN.
   See [references/warm-up.md](references/warm-up.md).
7. **NaN in the data.** Many averages stay NaN until `reset()`. Clean the data first.
8. **One object for two symbols.** An object is one series. Make one for each symbol and
   each period.
9. **The history twice.** `append` only a new bar that is closed. Do not `extend` again
   with bars that the object has seen.
10. **`compute()` for each live bar.** It copies all outputs. Use `value`, and
    `keep_history=N` for a feed that does not end.
    See [references/live.md](references/live.md).
11. **Look-ahead in the strategy.** The output of a bar uses this bar and older ones. A
    signal from the close of a bar can trade on the next bar at the earliest: shift it by
    one bar in a backtest.
12. **A `FutureWarning`.** 13 classes have a corrected definition behind a keyword. Pass
    the corrected value in new code.
    See [references/definitions.md](references/definitions.md).

## Open the page that you need

| For | Open |
|---|---|
| a class for a purpose, a TA-Lib name, an indicator or a metric | [references/choosing.md](references/choosing.md) |
| live bars, many symbols, memory, threads | [references/live.md](references/live.md) |
| `None`, NaN, zeros at the start | [references/warm-up.md](references/warm-up.md) |
| a `FutureWarning`, or one of the 13 classes | [references/definitions.md](references/definitions.md) |
| returns, equity, P&L, trades; several metrics | [references/metrics.md](references/metrics.md) |
| several indicators that share a node, or an indicator of an indicator | [references/pipelines.md](references/pipelines.md) |
| pandas, Polars, Arrow, sessions | [references/data.md](references/data.md) |
| a Rust project | [references/rust.md](references/rust.md) |

All classes with inputs, parameters and outputs, for this version:
[indicators](https://github.com/kimnt93/taflow/blob/main/docs/INDICATORS.md) and
[metrics](https://github.com/kimnt93/taflow/blob/main/docs/METRICS.md).
