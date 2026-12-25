The examples of `docs/INDICATORS.md` at `250740e`, version 0.1.2.

```python
from taflow import SimpleMovingAverage

ind = SimpleMovingAverage(timeperiod=30)         # configuration only
ind.extend(close)                                # historical backfill
ind.append(float(close[-1]))                     # O(1) live update
ind.value                                        # latest value, None during warm-up
ind.compute()                                    # full aligned series
len(ind)                                         # bars consumed
ind.reset()                                      # clear state and history in place
```

```rust
use taflow::indicators::SimpleMovingAverage;
use taflow::stream::StreamingIndicator;

fn calculate_simple_moving_average(
    close: &[f64],
) -> taflow::TaResult<Vec<f64>> {
    let mut simple_moving_average = SimpleMovingAverage::new(30)?;
    let mut output = Vec::with_capacity(close.len());
    simple_moving_average.extend_slice_into(close, &mut output);
    Ok(output)
}
```

```python
from taflow import SimpleMovingAverage, MoneyFlowIndex

SimpleMovingAverage(timeperiod=30).extend(close)
MoneyFlowIndex(timeperiod=14).extend(high, low, close, volume)
```
