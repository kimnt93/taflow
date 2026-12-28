---
name: taflow-add-metric
description: >-
  The steps to add a metric of a strategy or a backtest to taflow (such as a ratio, a drawdown
  or a statistic of trades), with every file that needs a change. Open it to add, repair,
  rename or remove a class of taflow.metrics or of the crate taflow-metrics.
---

# Add or repair a metric

The metrics follow [AGENTS.md](../../../AGENTS.md) in their names, files and lifecycle, too. Read
[taflow-coding](../taflow-coding/SKILL.md) for the code and
[taflow-testing](../taflow-testing/SKILL.md) for the tests.

`GrossLoss` is a small model: search for its name and its file name, and you see every place.
`<name>` is the full name in snake_case.

1. Look whether it is there: [docs/METRICS.md](../../../docs/METRICS.md).
2. **Calculation:** `crates/taflow-metrics/src/metrics/<name>.rs` and `<name>_test.rs`, and both
   in `mod.rs` there.
3. **Common rules:** add the metric to
   `crates/taflow-metrics/tests/metric_rules/subjects.rs`.
4. **Binding:** `crates/taflow-python/src/metrics/<name>.rs`, and `mod` and `add_class` in
   `mod.rs` there.
5. **Python class:** `python/taflow/metrics/<name>.py`. Import it and add it to `__all__` in
   `python/taflow/metrics/__init__.py`.
6. **Reference:** a `MetricSpec` in `scripts/verification/metrics/registry.py`, with the
   library or the source of the formula. For a formula with NumPy, add its calculation to
   `scripts/verification/metrics/correctness.py`, under the name that the `MetricSpec` gives.
7. **Tests:** `tests/metrics/<name>_test.py`, against the reference, with parts and with
   `append`.
8. **Build, and write the generated files:**

   ```bash
   uv run --no-sync maturin develop --release --locked
   uv run --no-sync python scripts/gen_metrics_doc.py
   uv run --no-sync python tests/api/regenerate.py python
   ```

9. **Changelog:** a line in `CHANGELOG.md`.
10. **The report:** `uv run --no-sync python scripts/verification/metrics/correctness.py` writes
    `verify/metrics/CORRECTNESS.md`. The documents name the number of metrics, 57, too. You can
    leave this step to the maintainers: say so in the pull request.

A metric has no `keep_history`: it stores no outputs. It takes its input through `from_...`
methods, and it takes an input whole or not at all.
