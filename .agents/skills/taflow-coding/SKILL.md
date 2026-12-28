---
name: taflow-coding
description: >-
  How to write the code of taflow: the Rust state of an indicator, its speed, the Python
  class around it, docstrings, types and validation. Open it before you write or change any
  Rust or Python code in crates/ or python/, also for one method, a parameter, a docstring or
  a faster loop.
---

# Write code for taflow

[AGENTS.md](../../../AGENTS.md#the-lifecycle) has the lifecycle that every state has, and what
`append` and `extend` must never do. This page has the rest.

## The Rust state

- Implement `StreamingIndicator` for single-input/single-output states. For
  multi-input or multi-output states, use equivalent inherent methods and a
  typed `*Value` struct rather than unlabelled internal tuples.

GOOD Rust production shape:

```rust
// variable_period_moving_average.rs
pub struct VariablePeriodMovingAverage {
    // bounded persistent state
}

impl VariablePeriodMovingAverage {
    pub fn new(/* configuration */) -> TaResult<Self> { /* ... */ }
    pub fn append(&mut self, value: f64, period: f64) -> Option<f64> { /* ... */ }
    pub fn extend_slices_into(
        &mut self,
        values: &[f64],
        periods: &[f64],
        output: &mut Vec<f64>,
    ) -> TaResult<()> { /* ... */ }
    pub fn value(&self) -> Option<f64> { /* ... */ }
    pub fn reset(&mut self) { /* ... */ }
}
```

## Rust performance rules

- Use an O(1) recurrence or rolling add/remove state when the formula permits.
  Use fixed rings/`Window`, monotonic extrema, sorted rings, seeded EMA helpers,
  and existing moving-average states before creating another implementation.
- Do not assume a theoretically better algorithm is faster. Benchmark the
  canonical Python adapter and the Rust kernel at cold start, 1k/10k/100k/1M
  vectors, warmed scalar continuation, chunked continuation, and independent
  streams.
- Empty-state bulk acceleration must leave the exact state produced by scalar
  replay so later `append` calls remain chunk invariant. If floating-point
  reassociation changes the contract, keep the stable order or prove the oracle
  tolerance and document why bitwise equality is impossible.

## Python adapter contract

- The public API is the canonical CamelCase class. TA-Lib names are metadata
  aliases/mappings (for example `MathSin` maps to TA-Lib `SIN`); do not expose
  a second numerical implementation or any snake-case indicator function.
- The same class-only rule applies inside Python: constructors, lifecycle
  methods, converters, and bindings may delegate to the native state, but no
  module-level function may calculate or wrap an indicator result. The canonical
  batch call is `ClassName(...).compute()`.
- Every indicator class exposes the same operations:
  `append`, `extend`, `value`, `compute`, `reset`, and `__len__`.
  `append`, `extend`, and `reset` mutate and return `self` for fluent use.
  Callers read the latest scalar/tuple through `value`.
- Constructors accept configuration only and always create a fresh empty state.
  Input series are never constructor parameters; do not accept empty placeholder
  arrays, optional series, or `None` as an implicit stream. Configuration
  parameters have documented defaults unless the caller must make a genuine
  semantic choice. `extend` accepts every ordered input stream; `append`
  accepts one scalar per stream in that order. Reject misaligned multi-series
  input before mutating native state.
- Python adapters do not maintain a duplicate length counter. `__len__` must
  delegate to the native state (or an existing shared protocol), while Rust
  remains the source of truth for processed-bar counts and histories.
- Docstrings must be specific enough for IDE completion and generated docs:
  describe the formula/contract, every parameter and default, input ordering,
  warm-up, output names/order and type, fluent lifecycle returns, validation,
  oracle/name mapping, and any causal alignment or definition variant. Avoid
  placeholders such as “object”, “values”, or “updated adapter or output”.
- Type annotations must reflect the concrete contract: `append`, `extend`, and
  `reset` return the quoted concrete class name (for example
  `-> "ParabolicMovingAverageStop"`), never `object` or a generic base class;
  `compute` returns `np.ndarray` or an explicit tuple of arrays; `value`
  returns the corresponding scalar/tuple or `None`.

Every public Python adapter should follow this complete lifecycle shape; the
native state remains the source of truth for arithmetic, history, and length:

```python
from typing import Any

import numpy as np

from taflow._native import PositiveVolumeIndexOperator as _Native
from taflow._series import as_float64_series


class PositiveVolumeIndex:
    """Persistent Positive Volume Index.

    Rust owns the persistent state and arithmetic; Python converts containers
    only. ``append``, ``extend``, and ``reset`` are fluent, ``value`` exposes
    the latest result, and ``compute`` returns aligned history. Required input
    histories are ``close`` and ``volume``; warm-up is represented by ``NaN``.
    The oracle/name mapping is TA-Lib ``PVI`` when available.
    """

    def __init__(self) -> None:
        """Initialize an empty configured adapter."""
        self._state = _Native()

    def append(self, close: float, volume: float) -> "PositiveVolumeIndex":
        """Append one close/volume observation and return this adapter."""
        self._state.append(float(close), float(volume))
        return self

    def extend(self, close: Any, volume: Any) -> "PositiveVolumeIndex":
        """Append aligned close and volume series and return this adapter."""
        self._state.extend(as_float64_series(close), as_float64_series(volume))
        return self

    @property
    def value(self) -> float | None:
        """Return the latest native result, or ``None`` during warm-up."""
        return self._state.value

    def compute(self) -> np.ndarray:
        """Return the aligned native output history as a NumPy array."""
        return self._state.compute()

    def reset(self) -> "PositiveVolumeIndex":
        """Reset native state and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the processed-bar count delegated to native state."""
        return len(self._state)
```

In the package these imports are relative: `from .._native import ...`. An adapter also takes
`keep_history`, as its neighbours do; `tests/test_keep_history.py` asks every class for it.

A constructor with parameters describes each of them:

```python
class EqualHighsLows:
    def __init__(self, eq_len: int = 3) -> None:
        """Initialize an empty configured indicator.

        Parameters
        ----------
        eq_len : int, default 3
            Equality lookback in bars.
        """
        self._state = _Native(eq_len)
```

BAD Python shapes:

```python
class Mavp:  # abbreviated canonical class
    ...

def variable_period_moving_average(values, periods):
    return VariablePeriodMovingAverage(values, periods).compute()
```

The snippets describe structure, not permission to use placeholder bodies in
finished code. Production methods, docstrings, types, validation, and tests must
be complete.
