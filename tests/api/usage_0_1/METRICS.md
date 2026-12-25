The examples of `docs/METRICS.md` at `250740e`, version 0.1.2.

```python
from taflow.metrics import SharpeRatio

returns = [0.01, -0.004, 0.006, 0.002]
next_return = 0.003
sharpe_ratio = SharpeRatio(
    periods_per_year=252.0,
    annual_risk_free_rate=0.03,
    nan_policy="omit",
).from_returns(returns)

sharpe_ratio.append(next_return)
current_value = sharpe_ratio.value
computed_value = sharpe_ratio.compute()
sharpe_ratio.reset()
```

```rust
use taflow_metrics::metrics::SharpeRatio;
use taflow_metrics::NanPolicy;

fn calculate_sharpe_ratio(
    returns: &[f64],
) -> taflow_metrics::MetricResult<Option<f64>> {
    let mut sharpe_ratio = SharpeRatio::new(252.0, 0.03, NanPolicy::Omit)?;
    sharpe_ratio.from_returns(returns)?;
    Ok(sharpe_ratio.compute())
}
```
