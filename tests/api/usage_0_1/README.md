The examples of `README.md` at `250740e`, version 0.1.2.

```python
from taflow import AverageTrueRange, ExponentialMovingAverage

ema = ExponentialMovingAverage(timeperiod=12).extend(close)
ema.append(next_close)
ema_history = ema.compute()
ema_latest = ema.value

atr = AverageTrueRange(timeperiod=14).extend(high, low, close)
atr_history = atr.compute()
```

```rust
use taflow::indicators::{AverageTrueRange, ExponentialMovingAverage};
use taflow::stream::StreamingIndicator;

fn calculate(
    high: &[f64],
    low: &[f64],
    close: &[f64],
    next_close: f64,
) -> taflow::TaResult<()> {
    let mut ema = ExponentialMovingAverage::new(12)?;
    let mut ema_history = Vec::new();
    ema.extend_slice_into(close, &mut ema_history);
    ema.append(next_close);
    let ema_latest = ema.value();

    let mut atr = AverageTrueRange::new(14)?;
    let mut atr_history = Vec::new();
    atr.extend_slices_into(high, low, close, &mut atr_history)?;
    Ok(())
}
```
