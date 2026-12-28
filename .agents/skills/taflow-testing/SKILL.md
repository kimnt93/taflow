---
name: taflow-testing
description: >-
  How to test and check taflow: what a test must compare, which library is the reference, what
  the CI runs, what must pass before a change is done, and when a benchmark may run. Open it
  before you write or change a test, compare an indicator with another library, run the checks
  before a pull request, or measure the speed.
---

# Test and check taflow

## While you work

`make build` or `uv run --no-sync maturin develop --release --locked` puts the changed Rust code
into the environment. Python tests use the code of the last build. Then run the tests of the
class and the examples of the documents:

```bash
uv run --no-sync pytest -q tests/simple_moving_average_test.py tests/test_docs_examples.py
cargo test --locked -p taflow simple_moving_average
```

## What the CI runs

Run these before a pull request:

| Command | Checks | Took |
|---|---|---|
| `cargo fmt --all --check` | the format of the Rust code; `cargo fmt --all` repairs it | 3 seconds |
| `make lint` | clippy, where a warning is an error | 35 seconds |
| `cargo test --locked -p taflow -p taflow-metrics` | the Rust tests | 58 seconds |
| `uv run --no-sync pytest -q` | all Python tests | 3 minutes 47 seconds |

The times are from two desktop computers that were busy. The CI also runs the Python tests on
3.10, 3.14 and 3.15, compares the public Rust interface and checks the licences of the
dependencies.

## Required gates

Before declaring an indicator complete, run its separate
`<class_name>_test.rs` Rust tests, separate `<class_name>_test.py` Python tests,
canonical Python lifecycle audit, and Python-class-versus-external-oracle
comparison. Before repository-wide completion, run:

```bash
cargo test --workspace
uv run pytest -q
make check
uv run python scripts/verification/interfaces.py
uv run python scripts/verification/benchmark.py  # only with explicit user authorization
cargo fmt --all --check
git diff --check
```

[AGENTS.md](../../../AGENTS.md#what-must-not-change) says when a benchmark may run. `make check`
runs all Python tests and the comparison, and writes `verify/CORRECTNESS.md`.
Verification executables live under `scripts/verification/`; `verify/` contains
only the two aggregate reports and per-indicator evidence.

## Correctness and source mapping

- Compare implementations only through the public Python class API. The TAFlow
  side of every external-oracle assertion must be produced by constructing the
  canonical class and calling `.compute()` (plus its lifecycle methods for
  invariance tests). Do not compare an external library against a Rust free
  function, Python free function, private batch helper, or a duplicated local
  formula. Rust tests establish state-machine behavior; Python-versus-reference
  tests establish external numerical correctness.
- Record both names whenever they differ: canonical TAFlow class/name and
  oracle name (for example `MathSin` ⇔ `SIN`, `RollingCov` ⇔ Polars
  `rolling_cov`). Never infer equivalence from similar names alone.
- Choose the independent oracle in this priority order:
  1. TA-Lib;
  2. Polars;
  3. pandas;
  4. pandas-ta-classic;
  5. a pinned public GitHub implementation with license and commit/version.
- For numerical correctness, compute actual values with
  `CanonicalClass(...).compute()` and expected values with the external
  reference library. Compare every output, NaN/warm-up placement, defaults,
  output ordering, and a parameter matrix. Include random, constant, monotonic,
  repeated-extrema, and minimum-length inputs. Test reset/replay, chunking,
  cold-start, and warmed continuation separately through the same class
  lifecycle. Oracle import/errors are failures, never skipped self-checks.
- Mark a result `MATCH` only for numerical parity within the declared tolerance.
  Use `VARIANT` for a proven contract/definition difference and explain it.
  Native lifecycle equality is `INVARIANT`, not external correctness evidence.
- Correctness reports and benchmark reports must name the oracle/source and its
  version. A function with no external equivalent must explicitly say so.
- Python correctness tests must compare the canonical class API against the
  selected independent target library. Generate deterministic random series
  (along with constant, monotonic, repeated-extrema, and minimum-length cases),
  compare every output and warm-up position with the target, and exercise reset,
  chunked `extend`, and scalar `append` through the same class. A lifecycle-only
  test is not sufficient when an external oracle exists.

`assert_registered_oracle_match` of `tests/oracle_assertions.py` does the comparison with the
registered reference on these series. The shape of a test:

```python
# tests/variable_period_moving_average_test.py
def test_variable_period_moving_average_matches_reference():
    actual = VariablePeriodMovingAverage().extend(values, periods).compute()
    expected = external_library_reference(values, periods)
    np.testing.assert_allclose(actual, expected, equal_nan=True)
```

BAD:

```python
# BAD correctness comparison: compares a local function instead of the class.
actual = variable_period_moving_average(values, periods)
```

## Performance comparison

- Benchmark against the same highest-priority library used for correctness.
  Do not benchmark against TA-Lib when Polars is the correctness oracle, or
  against self when an external oracle exists.
- Report final TAFlow-versus-oracle results only. Do not advertise improvement
  relative to an earlier TAFlow implementation in README comparison sections.
- Correctness is a gate: a timing row cannot be `MATCH` unless its configured
  oracle comparison passes first.
