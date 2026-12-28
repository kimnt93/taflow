# Guard of the public interface

These tests fail when the public interface or an output of version 0.1.2
changes. `250740e` is the commit of that version.

| File | Holds |
|---|---|
| `python_api.json` | every name of `taflow`, `taflow.indicators`, `taflow.metrics`, `taflow.op` and `taflow.executions`, with its parameters, defaults and methods; the base of an enum; `"exported": false` for a name that `__all__` leaves out; the names that each other public submodule defines |
| `rust_api/*.txt` | the `cargo public-api` listing of the published crates; a line `pub use A as B` says that both paths lead to one type |
| `golden_250740e.npz` | the outputs of every indicator class on one series, and that series |
| `intended_changes.json` | the classes whose outputs changed on purpose, as `{"ClassName": "<link of the issue>"}` |
| `intended_outputs.npz` | the outputs of those classes after the change; it exists once a class is listed |
| `usage_0_1/` | the examples of the README and the documents of 0.1.2 |
| `pipeline_rules/logic.json` | the rules of a `Pipeline` bar, and a planted fault for each; `tests/test_pipeline.py` holds their tests |
| `history_rules/logic.json` | the rules of `keep_history`, and a planted fault for each; `tests/test_keep_history.py` holds their tests |
| `time_unit_rules/logic.json` | the rules of a timestamp with a unit, and a planted fault for each; `tests/test_time_units.py` holds their tests |

Every class runs with its default parameters, except two: `FracDiff` has a
default window longer than the series, and `BreakOfStructureChangeOfCharacter`
gives no signal in 0.1.2 with the default `swing_length` of 5, so it runs with 1.
Every class gives a signal on the series, and a test keeps it so.

## After a change

- **A test fails:** the change breaks callers of 0.1.2. Fix the code.
- **Only last digits differ, and the message names your processor:** the
  baseline comes from a processor with FMA and AVX2. Without them the C library
  rounds a few functions differently: seven classes on this series, each by less
  than 1e-13 relative. Check whether the same classes differ without your
  change, and let CI decide.
- **Another system:** Windows, macOS and musl have a C library of their own.
  On x86-64, `C_LIBRARY_CLASSES` in `golden_outputs.py` names the classes that
  it changes, and only these get a tolerance of 1e-11. Another architecture
  compares every class with 1e-8 relative and 1e-10 absolute.
- **A warning names an addition:** add it to the baselines, with a build of
  your change installed:

  ```bash
  uv run python tests/api/regenerate.py             # or: python, golden, rust
  ```

  The command only adds. It refuses, and writes nothing, when the build drops
  or changes an old entry.
- **An output changes on purpose:** add the class and its issue to
  `intended_changes.json`, then run `regenerate.py golden` with a build of your
  change. It stores the new outputs in `intended_outputs.npz`; the archive of
  0.1.2 stays. From then on the class must give the stored outputs. A second
  change on purpose needs its own issue: replace the link and run the command
  again. The entry fails as soon as the outputs are those of 0.1.2 again:
  remove it and run the command.

The Rust listing needs a nightly toolchain and `cargo public-api`; without them
the test says so and gives the commands to install both. CI compares it in the
job `Rust`. The listing does not show a removed cargo feature, a removed default
body of a trait method, or a private field added to a struct that had only
public ones: look for these by hand. A renamed type keeps its old name with
`pub use New as Old`; the guard refuses a type alias (`pub type Old = New`).

## How the baselines were made

From a build of `250740e`, with the `Cargo.lock` of the first commit that has
one, on x86-64 with Python 3.13 and Rust 1.98.1. `<clean>` is an empty
directory and `<python>` an environment with the locked development
dependencies (`uv sync --locked --no-install-project`):

```bash
git archive 250740e | tar x -C <clean>
git show d19dbf9:Cargo.lock > <clean>/Cargo.lock
(cd <clean> && maturin build --release --locked --out dist --interpreter <python>)
uv pip install --python <python> --no-deps <clean>/dist/taflow-*.whl
<python> tests/api/regenerate.py --create --source <clean>
```
