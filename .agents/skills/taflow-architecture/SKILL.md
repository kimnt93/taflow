---
name: taflow-architecture
description: >-
  Where everything of the taflow repository is, and which file a class, a test, a binding or
  an export belongs in. Open it before you add, move, rename, split or delete a file, a class
  or an export, when you find two versions of one indicator, or when you do not know where
  something is.
---

# Architecture of taflow

[AGENTS.md](../../../AGENTS.md) has the rules on names, one implementation and import files. This
page has the places.

| Folder | Holds |
|---|---|
| `crates/taflow-core` | the indicators and their calculation, in Rust |
| `crates/taflow-metrics` | the metrics, in Rust |
| `crates/taflow-python` | the binding between Rust and Python |
| `python/taflow` | the Python classes, pipelines and converters; no calculation |
| `docs` | the guides; `INDICATORS.md` and `METRICS.md` are generated |
| `skills` | the skills for projects that use the package |
| `.agents/skills` | the skills for work on taflow, such as this one |
| `tests` | the Python tests; the Rust tests stand beside the code |
| `scripts/verification` | the comparison with other libraries, and its registry |
| `verify` | the reports of the comparison; scripts write them |
| `benches` | scripts that measure the speed |

## The files of a class

- Derive the module filename mechanically from the full canonical class name
  using snake_case; do not use abbreviations, TA-Lib aliases, or family buckets.
  `VariablePeriodMovingAverage` therefore lives in
  `crates/taflow-core/src/indicators/variable_period_moving_average.rs` and
  `python/taflow/indicators/variable_period_moving_average.py`.
- Every indicator implementation and its tests use the same mechanically
  derived full-name path. Rust files are `<snake_case_class>.rs` with a
  matching `<snake_case_class>_test.rs`; Python files are
  `python/taflow/indicators/<snake_case_class>.py` with matching tests under
  `tests/`. A class may not be implemented in a differently named alias file.
- The Rust implementation module owns the class/state and its associated
  multi-output value type. Small helper types used only by that class stay in
  its implementation file; helpers genuinely shared by several classes live in
  a narrowly named helper module. Aggregation files such as
  `operator_states.rs` must not contain public TA state classes.
- The public and internal indicator surface is class/state-only. Users and
  internal callers construct the persistent state and use its lifecycle. A
  specialized bulk path, when justified, must be a method of that same state,
  must leave the same post-run state as scalar replay, and must never become a
  second implementation or Python execution path.
- Python indicator modules under `taflow/indicators/` are the canonical adapter
  implementations. `taflow/indicators/__init__.py` and `taflow/__init__.py`
  are import surfaces only and may contain imports/re-exports, but no numerical
  logic or compatibility implementation. Each canonical class is exported from
  `taflow/indicators` and from the top-level `taflow` surface.
- The PyO3 binding follows the same one-file/one-class rule. A binding module
  such as `crates/taflow-python/src/indicators/candle_hikkake.rs` owns the
  `CandleHikkake` operator binding; do not place multiple public indicator
  classes in `state_api.rs`, `state_helpers.rs`, or another aggregation module.
  Binding `mod.rs` and `lib.rs` contain declarations, imports, and registration
  only.
- The canonical Rust core indicator directory is
  `crates/taflow-core/src/indicators/`; migrate legacy `stream/` modules and
  their matching tests there while preserving one class per file and updating
  declarations/re-exports. Do not leave duplicate implementations in both
  directories.
- Remove duplicate indicator modules and aliases when their names represent the
  same calculation (for example `rolling_vwap.py`,
  `rolling_volume_weighted_average_price.py`, and `vwap.py`). Keep the complete
  canonical class/module name and retain shorter names only as explicit oracle
  or metadata aliases. Update all exports, bindings, registries, tests, and
  documentation to point at that canonical implementation.

For a class named `VariablePeriodMovingAverage`, create or maintain this shape:

```text
crates/taflow-core/src/indicators/
├── variable_period_moving_average.rs
├── variable_period_moving_average_test.rs
└── mod.rs                                      # declarations/re-exports only

crates/taflow-python/src/indicators/
├── variable_period_moving_average.rs           # the binding
└── mod.rs                                      # declarations/re-exports only

python/taflow/indicators/
├── variable_period_moving_average.py
└── __init__.py                                 # imports/re-exports only

tests/
└── variable_period_moving_average_test.py

verify/
└── ...                                         # Python class vs external oracle
```

A metric has the same shape in `crates/taflow-metrics/src/metrics/`,
`crates/taflow-python/src/metrics/`, `python/taflow/metrics/` and `tests/metrics/`.

GOOD Rust module and test shape:

```rust
// mod.rs — declarations and re-exports only
mod variable_period_moving_average;
pub use variable_period_moving_average::VariablePeriodMovingAverage;

#[cfg(test)]
mod variable_period_moving_average_test;
```

```rust
// variable_period_moving_average_test.rs
use super::variable_period_moving_average::VariablePeriodMovingAverage;

#[test]
fn matches_expected_state_lifecycle() {
    // Exercise the class methods; do not call a free-function implementation.
}
```

BAD Rust shapes:

```rust
pub struct Mavp { /* abbreviated canonical class */ }
pub struct VariablePeriodMovingAverage { /* ... */ }

pub fn variable_period_moving_average(/* ... */) -> Vec<f64> {
    /* parallel free-function implementation */
}

#[cfg(test)]
mod tests { /* test code inside the production implementation file */ }
```
