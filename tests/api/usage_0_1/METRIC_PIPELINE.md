The examples of `docs/METRIC_PIPELINE.md` at `250740e`, version 0.1.2.

```python
import numpy as np
from taflow.metrics import (
    AnnualizedReturn, CalmarRatio, MaximumDrawdown, MetricPipeline,
    SharpeRatio, SortinoRatio, TotalReturn,
)

period_pnl = np.array([500.0, -250.0, 300.0, 100.0])
capital = 100_000.0
returns = np.array([0.005, -0.0025, 0.003, 0.001])
log_returns = np.log1p(returns)
equity = capital * np.r_[1.0, np.cumprod(1.0 + returns)]
report = MetricPipeline()
report.add("total", TotalReturn())
report.add("annual", AnnualizedReturn(252.0))
report.add("sharpe", SharpeRatio(252.0, 0.03))
report.add("sortino", SortinoRatio())
report.add("drawdown", MaximumDrawdown())
report.add("calmar", CalmarRatio(252.0))
report.from_pnl(period_pnl, initial_capital=capital)

values = report.compute()
values["sharpe"]
```

```python
live = MetricPipeline()
live.add("sharpe", SharpeRatio()).add("drawdown", MaximumDrawdown())
live.from_pnl([], initial_capital=100_000.0)
feed = [500.0, -250.0, 300.0]
backfill = period_pnl
for event in feed:
    live.append(event)
current = live.value
live.reset().extend(backfill)
```
