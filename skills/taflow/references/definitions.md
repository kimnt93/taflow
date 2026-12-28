# The 13 corrected definitions

These classes had a wrong or surprising definition in 0.1.2. A keyword gives the corrected
one. Without the keyword you get the old result and a `FutureWarning`. From 1.0 the
corrected one is the default.

Pass this in new code:

| Class | In new code | As in 0.1.2 |
|---|---|---|
| `BarsSince` | `before_first="nan"` | `before_first="zero"` |
| `HighestSince` | `before_first="nan"` | `before_first="start"` |
| `LowestSince` | `before_first="nan"` | `before_first="start"` |
| `SessionVolumeLevels` | `bin_size=1.0` | `bin_size=None` |
| `RollingCalmar` | `basis="fraction"` | `basis="absolute"` |
| `RollingRecoveryFactor` | `basis="fraction"` | `basis="absolute"` |
| `BreakOfStructureChangeOfCharacter` | `structure_from="swings"` | `structure_from="bars"` |
| `RollingVarianceRatio` | `ratio_of="horizons"` | `ratio_of="series"` |
| `ProjectionBands` | `center="bands"` | `center="mean"` |
| `OrderBlock` | `block="candle"` | `block="leg"` |
| `FractalDimension` | `rescaled_range_of="returns"` | `rescaled_range_of="prices"` |
| `metrics.AverageDrawdown` | `peak_tolerance="rounding"` | `peak_tolerance="zero"` |
| `metrics.ConditionalDrawdownAtRisk` | `peak_tolerance="rounding"` | `peak_tolerance="zero"` |

`bin_size` is the width of a bin in units of the price: choose it for the instrument. 1.0
is only an example.

```python
from taflow import BarsSince

condition = [False, False, True, False]
print(BarsSince(before_first="nan").extend(condition).compute())   # [nan nan  0.  1.]
print(BarsSince(before_first="zero").extend(condition).compute())  # [0. 1. 0. 1.]
```

- In code that exists, the keyword changes the numbers. Do not change it without a word:
  tell the user. To silence the warning and keep the numbers, pass the value of 0.1.2.
- Do not hide the `FutureWarning` with a filter.
- `ActiveZoneList.advance` changes in 1.0 too. Use `advance_flags`.

[Definitions that change in 1.0](https://github.com/kimnt93/taflow/blob/main/docs/PYTHON.md#definitions-that-change-in-10)
says what each keyword changes.
