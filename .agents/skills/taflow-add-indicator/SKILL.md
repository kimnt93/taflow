---
name: taflow-add-indicator
description: >-
  The steps to add an indicator to taflow, with every file that needs a change, the scans
  before and after, and what to do when no library has the indicator. Open it to add, repair,
  rename or remove an indicator, to change its parameters or outputs, or to work through a
  batch of indicators.
---

# Add or repair an indicator

Read [taflow-coding](../taflow-coding/SKILL.md) for the code and
[taflow-testing](../taflow-testing/SKILL.md) for the tests.

## Before

Before editing an indicator, an AI agent must inspect the existing canonical
surface and all aliases instead of assuming the requested name is unused:

```bash
rg -n "VariablePeriodMovingAverage|variable_period_moving_average|Mavp|MAVP" \
  crates python tests verify
rg --files crates/taflow-core/src/indicators python/taflow/indicators tests \
  | sort
```

[docs/INDICATORS.md](../../../docs/INDICATORS.md) lists every class with its TA-Lib name.

## The order

1. Resolve the full canonical class name and the independent external oracle.
   Reject shortened names before creating files.
2. Locate every existing implementation, export, binding, test, registry entry,
   documentation entry, and compatibility alias. Determine which code is the
   canonical class and which duplicate/free-function paths must be removed.
3. Put the Rust class in exactly one full-name implementation file and its Rust
   tests in the matching `_test.rs` file.
4. Put the Python adapter class in exactly one full-name implementation file and
   its Python tests in the matching `_test.py` file under `tests/`.
5. Keep `mod.rs`, `lib.rs`, and `__init__.py` limited to declarations, imports,
   and re-exports. Update registries as metadata only; do not place calculations
   there.
6. Compare `CanonicalClass(...).compute()` with the selected external library.
   Exercise `append`, `extend`, `value`, and `reset` separately for lifecycle
   invariance.
7. Remove obsolete abbreviated classes, indicator free functions, inline tests,
   duplicate implementations, and imports of those removed symbols.
   [What must not change](../../../AGENTS.md#what-must-not-change) says which old names stay.

## The places

Take the class that is most like yours as the model. For one input and one output that is
`ZeroLagExponentialMovingAverage`: search for its name and its file name, and you see every
place. `<name>` is the full name in snake_case.

1. **Calculation:** `crates/taflow-core/src/indicators/<name>.rs`, and its tests in
   `<name>_test.rs` beside it. Declare both in `mod.rs` there: `mod`, `#[cfg(test)] mod`,
   `pub use`.
2. **Limits of the parameters:** add the constructor to
   `crates/taflow-core/tests/input_contract/constructors.rs`, and what it refuses to
   `refusals.txt` beside it. Both lists have the order of the alphabet. Copy the lines of the
   model, and run `cargo test --locked -p taflow --test input_contract`.
3. **Binding:** `crates/taflow-python/src/indicators/<name>.rs`, its `mod` and `pub use` in
   `mod.rs` there, and `m.add_class` in `crates/taflow-python/src/lib.rs`.
4. **Python class:** `python/taflow/indicators/<name>.py`, with `keep_history`. Import it and
   add it to `__all__` in `python/taflow/indicators/__init__.py` and in
   `python/taflow/__init__.py`.
5. **Reference:** `scripts/verification/registry.py` says which library the class is compared
   with. `WICKRA_BINDINGS` has the most classes that TA-Lib does not have. If no library has it,
   follow [Without a library](#without-a-library).
6. **Tests:** `tests/<name>_test.py`.
7. **Build, and write the generated files:**

   ```bash
   uv run --no-sync maturin develop --release --locked
   uv run --no-sync python scripts/gen_indicators_doc.py
   uv run --no-sync python tests/api/regenerate.py python golden
   ```

   The first script writes `docs/INDICATORS.md`. The second adds the class to the stored
   interface and outputs, and refuses when an old one has changed.
8. **Numbers in the documents:** a class with one input also changes the count in
   `docs/PIPELINES.md`, and the list there if it stays NaN after a NaN. A failed test in
   `tests/test_pipeline.py` says so.
9. **Changelog:** a line in `CHANGELOG.md`.
10. **The report:** `make verify` compares every class and writes `verify/CORRECTNESS.md`. Then
    write its number of classes in place of the old one. This finds the places:
    `git grep -nw 393 -- README.md docs skills`. You can leave this step to the maintainers: say
    so in the pull request.

### Without a library

- Write the source of the formula into a row of `docs/DEFINITIONS.md`: author, title, year, and
  where the class differs from it.
- Write the check into `tests/formulas`, from the source and not from the Rust code. It works on
  plain lists and has the same default parameters as the class. Add it to `CHECKS` in
  `formula_checks.py`.
- Register the class in `scripts/verification/registry.py`: a `_formula("...")` in
  `NUMPY_BINDINGS`, and the kind of its input in `NUMPY_DOMAINS`. Write the same formula with
  NumPy into `numpy_oracle` in `scripts/verification/correctness.py`, under the text of
  `_formula`.

## After

After editing, scan the changed indicator again. Adapt the names in these
commands to the class being changed:

```bash
# Exactly one Rust and one Python production class definition should remain.
rg -n "(struct|class) VariablePeriodMovingAverage" crates python

# No same-named indicator free function should remain.
rg -n "(fn|def) variable_period_moving_average" crates python tests verify

# Tests must be in separate files; implementation/import files must contain no tests.
rg -n "#\[cfg\(test\)\]|#\[test\]|def test_" \
  crates/taflow-core/src/indicators/variable_period_moving_average.rs \
  python/taflow/indicators/variable_period_moving_average.py \
  python/taflow/__init__.py

# Review every shortened/external alias occurrence; only metadata mappings may remain.
rg -n "\b(Mavp|MAVP)\b" crates python tests verify docs
```

Interpret scan results rather than relying only on counts. A native binding may
also expose a Rust struct named `VariablePeriodMovingAverage`; that is part of
the Python adapter boundary, not permission for a second numerical
implementation. Any short alias found outside explicit metadata must be removed
or renamed. Finish by inspecting `git diff --check`, `git diff --stat`, and the
full diff for unintended generated or unrelated changes.

## A batch of indicators

- Before each batch, reread `AGENTS.md`, this page and the active plan, scan all aliases
  with `rg`, select ten remaining or structurally nonconforming functions,
  refactor them, and run correctness plus interface/style checks.
- Before each ten-indicator batch, inspect the checklist,
  then independently scan the repository. The generated checklist is a useful
  report but is not authoritative: a row can be stale, checked too early, or
  miss a duplicate/alias. Verify every claimed completion from source files,
  exports, bindings, tests, and the external-oracle report before updating it.
