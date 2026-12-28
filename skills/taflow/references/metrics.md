# Metrics of a strategy

Choose the method by what your numbers are. It is the first call after the constructor:

| Your numbers | Method |
|---|---|
| simple returns of each period, 0.01 for 1 % | `from_returns(returns)` |
| logarithmic returns | `from_log_returns(log_returns)` |
| the value of the account | `from_equity(equity)` |
| the profit of each period, in money | `from_pnl(pnl, initial_capital=...)` |
| the profit of each trade | `from_trades(trades)` |

Not every metric has every method, and for a metric that only counts or adds profits
`from_pnl` takes no `initial_capital`. Ask the class:

```python
import inspect

import taflow.metrics as metrics

for name in ("SharpeRatio", "WinRate", "Beta"):
    metric = getattr(metrics, name)
    print(name, inspect.signature(metric))
    for method in dir(metric):
        if method.startswith("from_"):
            print("  ", method, inspect.signature(getattr(metric, method)))
```

```python
from taflow.metrics import SharpeRatio

sharpe = SharpeRatio(periods_per_year=252.0, annual_risk_free_rate=0.03)
sharpe.from_returns([0.01, -0.004, 0.006, 0.002])
sharpe.append(0.003)            # one more return
assert sharpe.value == sharpe.compute()
```

## What goes wrong

- `periods_per_year` is 252 by default, which is right for daily bars of a stock market.
  Write the number of your bars: 365 for daily bars of a market that never closes.
- Percent in place of a fraction: 1 % is 0.01, not 1.
- The profit of trades is not a return of periods. `SharpeRatio` has no `from_trades`.
- `extend` or `append` before a `from_...` method raises a `ValueError`. For a live metric,
  start with an empty list: `SharpeRatio().from_returns([])`.
- `append` takes the same kind of number that the first method took. To choose another
  kind, make a new object: `reset()` keeps the choice.
- `value` is `None` with too few numbers. `MaximumDrawdown` is a fraction and not above 0:
  -0.1 is a loss of 10 % from the peak.
- `AverageDrawdown` and `ConditionalDrawdownAtRisk` need a keyword:
  see [definitions.md](definitions.md).

## Several metrics

```python
from taflow.metrics import MaximumDrawdown, MetricPipeline, SortinoRatio

report = MetricPipeline()
report.add("sortino", SortinoRatio()).add("drawdown", MaximumDrawdown())
report.from_equity([100.0, 101.0, 99.0, 102.0])
print(report.compute())         # a dict with the two names
```

Add every metric before the `from_...` call. All metrics must accept that call: `Beta`
needs a benchmark and `GrossLoss` takes no returns, so both raise a `TypeError` there.
[Metric pipeline](https://github.com/kimnt93/taflow/blob/main/docs/METRIC_PIPELINE.md)
and [all metrics](https://github.com/kimnt93/taflow/blob/main/docs/METRICS.md) have the
rest.
