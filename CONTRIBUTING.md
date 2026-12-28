# Contributing to taflow

This page is for a first change. The depth is in the pages below
[`.agents/skills/`](.agents/skills), which people and coding agents both use:

| Page | Holds |
|---|---|
| [Architecture](.agents/skills/taflow-architecture/SKILL.md) | where everything is, and the files of a class |
| [Code](.agents/skills/taflow-coding/SKILL.md) | the Rust state, its speed, the Python class |
| [Add an indicator](.agents/skills/taflow-add-indicator/SKILL.md) | every file, in order |
| [Add a metric](.agents/skills/taflow-add-metric/SKILL.md) | every file, in order |
| [Tests and checks](.agents/skills/taflow-testing/SKILL.md) | what a test compares, what the CI runs |
| [Pull request](.agents/skills/taflow-contributing/SKILL.md) | documents, changelog, generated files |

[AGENTS.md](AGENTS.md) has the rules that always apply. They count for people too.

## Set up

You need git, a C compiler, [Rust](https://rustup.rs) 1.87 or newer, and
[uv](https://docs.astral.sh/uv/). uv brings Python 3.13 if you do not have it.

```bash
git clone https://github.com/kimnt93/taflow
cd taflow
uv sync --locked --no-install-project --python 3.13
uv run --no-sync maturin develop --release --locked
```

The last command builds the Rust code and puts it into the environment `.venv`. It took
2 minutes 36 seconds the first time, on a desktop computer (Intel i5-14400) that was busy
with other work.

Run that command again after each change of a Rust file. Write `uv run --no-sync` in front of
every Python command: without `--no-sync`, uv builds the package once more. `just build` does
the last two commands, if you have [just](https://just.systems). `make dev` puts an editable debug
build into an environment of your own that is active; `make help` lists all commands.

## Your first change

The calculation of an indicator is in one Rust file, and its Python class only passes data. For
`SimpleMovingAverage`:

| File | Holds |
|---|---|
| `crates/taflow-core/src/indicators/simple_moving_average.rs` | the calculation; its tests stand beside it in `simple_moving_average_test.rs` |
| `crates/taflow-python/src/indicators/simple_moving_average.rs` | the binding |
| `python/taflow/indicators/simple_moving_average.py` | the Python class with its docstring |
| `tests/simple_moving_average_test.py` | the comparison with another library |

1. Write a test that fails without your change.
2. Change the code, and build it with the last command above.
3. Run the test of the class and the examples of the documents. The first command took 10
   seconds, the second 30 with the build:

   ```bash
   uv run --no-sync pytest -q tests/simple_moving_average_test.py tests/test_docs_examples.py
   cargo test --locked -p taflow simple_moving_average
   ```

4. Run [what the CI runs](.agents/skills/taflow-testing/SKILL.md#what-the-ci-runs). That took less than
   six minutes.

`make verify`, `make check` and `make bench` write the reports in `verify/`. Run them only when
a page above says so.

For a new class, follow [Add an indicator](.agents/skills/taflow-add-indicator/SKILL.md) or
[Add a metric](.agents/skills/taflow-add-metric/SKILL.md) from the first step to the last.

## Send the change

1. Fork the repository, and make a branch from `main` with a name such as `fix/ema-warm-up`.
2. Commit with a title of the form `type(area): what changes`. The types are `feat`, `fix`,
   `docs`, `test`, `perf`, `refactor`, `build` and `ci`. An id such as `taf-18` in the
   history is a number of the maintainers: you need none.
3. Open a pull request against `main`. It needs

   - tests for what it changes;
   - a line below `## [Unreleased]` in [CHANGELOG.md](CHANGELOG.md) when a user can notice the change;
   - the document of what it changes, in `docs/`;
   - green checks.

   Say in the text what changes, why, and how you tested it.

A larger change starts with an [issue](https://github.com/kimnt93/taflow/issues), so that nobody
works on something that does not fit.

## Report a bug

Open an [issue](https://github.com/kimnt93/taflow/issues) with

- the version (`python -c "import taflow; print(taflow.__version__)"`), the system and the
  Python or Rust version;
- the shortest code that shows it, with the data in it;
- what you got and what you expected, and where that comes from: another library with its
  version, or a source.
