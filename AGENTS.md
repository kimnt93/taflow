# TAFlow implementation rules

These rules apply to the entire repository. They define the required shape for
new indicators and for repairs to existing indicators.

This page has the rules that always apply. Before you change something, open the skill for
it below, and read it whole.

| Skill | Open it when you |
|---|---|
| [`taflow-architecture`](.agents/skills/taflow-architecture/SKILL.md) | look for the place of something, or add, move, rename or delete a file, a class or an export |
| [`taflow-coding`](.agents/skills/taflow-coding/SKILL.md) | write or change Rust or Python code of an indicator, a metric or a binding |
| [`taflow-add-indicator`](.agents/skills/taflow-add-indicator/SKILL.md) | add, repair, rename or remove an indicator, or work through a batch of them |
| [`taflow-add-metric`](.agents/skills/taflow-add-metric/SKILL.md) | add or repair a metric of a strategy |
| [`taflow-testing`](.agents/skills/taflow-testing/SKILL.md) | write a test, compare with another library, run the checks or measure the speed |
| [`taflow-contributing`](.agents/skills/taflow-contributing/SKILL.md) | change a document, commit, or open a pull request |

They are for work on taflow itself. The skills in [`skills/`](skills) are for projects that
use the package. [CONTRIBUTING.md](CONTRIBUTING.md) is the guide for a person.

## One indicator, one class, one implementation

- The canonical implementation is a persistent Rust state type in
  `crates/taflow-core/src/indicators/`. Python is an adapter only; it must not
  implement indicator arithmetic, rolling windows, warm-up, or output repair.
- Canonical class names must use complete descriptive words. Never shorten,
  abbreviate, contract, or preserve an abbreviated external-library name in a
  class name. For example, `RollingCorr`, `RollingCov`, `RollingStd`, and
  `Var` are invalid; use `RollingCorrelation`, `RollingCovariance`,
  `RollingStandardDeviation`, and `Variance`. An external short name such as
  TA-Lib `CORREL` belongs only in oracle/alias metadata.
- Implement each indicator exactly once, as its canonical CamelCase class/state.
  For example, implement `VariablePeriodMovingAverage`; do not also implement,
  retain, or export `fn variable_period_moving_average(...)` in Rust or
  `def variable_period_moving_average(...)` in Python. This prohibition applies
  even when the free function is described as a batch kernel, compatibility
  helper, convenience wrapper, or test oracle. Put scalar, slice, and bulk
  behavior on the class/state through inherent methods or the shared lifecycle
  trait. Private associated methods are allowed when they support the class;
  parallel free-function indicator implementations are not.
- Each canonical class must have its own implementation file. Do not place two
  canonical indicator classes in one file, split one canonical class across
  multiple implementation files, or define a canonical class in `mod.rs`,
  `lib.rs`, `__init__.py`, an aggregation module, or a shared helper module.
  Rust and Python must use the same full canonical class name and corresponding
  snake_case filename.
- Keep production implementation and tests in separate same-named files. The
  Rust tests for the example above live in
  `crates/taflow-core/src/indicators/variable_period_moving_average_test.rs`; its
  Python tests live in `tests/variable_period_moving_average_test.py`. An
  indicator implementation file must not contain an inline `#[cfg(test)] mod
  tests`, and a package/module initializer must not contain tests.
- `mod.rs`, `lib.rs`, Python `__init__.py`, and equivalent aggregation files are
  import surfaces only: module declarations, imports, and re-exports. They must
  not contain indicator logic, class definitions, free-function wrappers,
  tests, inline test helpers, or compatibility implementations. Rust test
  modules may be declared from `mod.rs` with `#[cfg(test)] mod
  variable_period_moving_average_test;`, but all test code stays in that test
  file.

## The lifecycle

- A state type must expose the same lifecycle:
  - `new(...) -> TaResult<Self>` for validated configuration;
  - `append(...)` for one chronological bar;
  - `value(&self)` for the latest result (`None` during scalar warm-up);
  - `reset(&mut self)` that restores fresh-state behavior without reallocating;
  - a slice/bulk extension path when it can improve throughput without changing
    post-run state or output bits.
- Warm-up belongs in Rust. Scalar warm-up is `None`; aligned histories contain
  `f64::NAN` at those positions. Batch, repeated `extend`, and scalar `append`
  must leave identical state and bitwise-identical histories.
- `append` must be allocation-free after construction. Retain bounded state;
  never retain full input history merely to calculate the next value.
- Release the GIL only for bulk work. Do not add `unsafe` or architecture-only
  build flags for ordinary kernels; use the repository's portable runtime
  dispatch where applicable.
- Convert supported containers once at the Python/Rust boundary using the
  shared series adapters. Never loop over bars or calculate indicator values in
  Python. Native `extend` must release the GIL around the Rust loop.

## What must not change

- Do not keep deprecated forwarding wrappers unless the user explicitly requires
  a compatibility transition that overrides this file.
  Exception, the transition from 0.1.2: while the version is 0.x, every public
  name, parameter, default and output of 0.1.2 stays. When a rename would drop
  one, keep the old name as a deprecated wrapper that only forwards to the
  canonical class.
- `tests/api` fails when a public name, parameter, default or output of 0.1.2
  changes. Fix the code, not the baseline; after an addition, run
  `uv run python tests/api/regenerate.py` (see `tests/api/README.md`).
- Run benchmark gates only when the user explicitly authorizes
  benchmarking. Do not run benchmark commands unless the user explicitly
  changes that instruction.
- Generated reports and README claims must agree with the results of the
  [required gates](.agents/skills/taflow-testing/SKILL.md#required-gates).
