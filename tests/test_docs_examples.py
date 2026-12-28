"""Executes the code examples of the pages in the root, of docs and of the skills.

Documentation that does not run is worse than none, so every Python fence in
the docs is executed. A document's fences run in order against one shared
namespace, the way a reader would follow it, so later blocks can use names
defined earlier. A ``text`` fence right after a Python fence is what it prints.

A page below ``skills/`` gets no names from here: an agent has only the page.

Snippets that are deliberately illustrative rather than runnable are matched
by SKIP_SNIPPETS, each with the reason.
"""

import contextlib
import io
import pathlib
import re

import numpy as np
import pytest

from scripts.verification.registry import NUMPY_BINDINGS, ReferenceKind

ROOT = pathlib.Path(__file__).resolve().parent.parent
SKILL_PAGES = sorted((ROOT / "skills").rglob("*.md"))
DOCS = [
    ROOT / "README.md",
    ROOT / "INSTALL.md",
    ROOT / "CONTRIBUTING.md",
    ROOT / "AGENTS.md",
    *sorted((ROOT / "docs").glob("*.md")),
    *SKILL_PAGES,
    *sorted((ROOT / ".agents" / "skills").rglob("*.md")),
]

SKIP_SNIPPETS = {
    "pip install": "shell",
    "make ": "shell",
    "git clone": "shell",
    "uv add": "shell",
    "maturin": "shell",
    "cargo": "shell",
    "SomeIndicator": "API summary with a placeholder class",
    "class MyAdapter": "illustrative adapter stub (MyContainer undefined)",
    "for tick in feed": "requires a live feed",
    "for tick in live_feed()": "requires a live feed",
    "feeds.items()": "requires a multi-symbol feed mapping",
    "per_symbol_arrays": "requires a multi-symbol feed mapping",
    "atr.extend(high_history": "API summary, not runnable",
    "MyContainer": "illustrative adapter stub",
    "# BAD correctness comparison": "calls a function that must not exist",
}


def base_namespace():
    """Fixture data under the names the documentation uses."""
    rng = np.random.default_rng(20260808)
    n = 500
    close = np.cumsum(rng.normal(0, 1, n)) + 100.0
    high = close + rng.random(n)
    low = close - rng.random(n)
    open_ = close + rng.normal(0, 0.2, n)
    volume = rng.random(n) * 1e6

    import pandas as pd

    import taflow
    from taflow import (
        AverageTrueRange,
        BollingerBands,
        ExponentialMovingAverage,
        SimpleMovingAverage,
        StochasticOscillator,
    )

    return {
        "np": np,
        "pd": pd,
        "taflow": taflow,
        "close": close,
        "high": high,
        "low": low,
        "open": open_,
        "o": open_,
        "h": high,
        "l": low,
        "c": close,
        "v": volume,
        "volume": volume,
        "history": close[:400],
        "next_close": float(close[400]),
        "price": close,
        "SimpleMovingAverage": SimpleMovingAverage,
        "ExponentialMovingAverage": ExponentialMovingAverage,
        "AverageTrueRange": AverageTrueRange,
        "BollingerBands": BollingerBands,
        "StochasticOscillator": StochasticOscillator,
        "frame": pd.DataFrame(
            {"open": open_, "high": high, "low": low, "close": close, "volume": volume}
        ),
        "sma": SimpleMovingAverage(timeperiod=10).extend(close).compute(),
    }


def snippets(path):
    return [code for code, _output in examples(path)]


def examples(path):
    """Return each Python fence with the text fence that follows it, or None."""
    fences = r"```python\n(.*?)```(?:\s+(?:It prints[^\n]*:\s+)?```text\n(.*?)```)?"
    return [
        (code, output or None)
        for code, output in re.findall(fences, path.read_text(), re.S)
    ]


def skip_reason(code):
    return next((why for frag, why in SKIP_SNIPPETS.items() if frag in code), None)


@pytest.mark.parametrize("path", DOCS, ids=lambda p: p.relative_to(ROOT).as_posix())
def test_doc_examples_run(path):
    """Run one document's snippets in order against a shared namespace."""
    blocks = examples(path)
    if not blocks:
        pytest.skip("no python examples")

    namespace = {} if path in SKILL_PAGES else base_namespace()
    executed = 0
    for index, (code, output) in enumerate(blocks):
        if skip_reason(code):
            assert path not in SKILL_PAGES, "every example of the skill runs"
            continue
        printed = io.StringIO()
        try:
            with contextlib.redirect_stdout(printed):
                exec(compile(code, f"{path.name} block {index}", "exec"), namespace)
        except Exception as error:  # noqa: BLE001 - report which block broke
            pytest.fail(
                f"{path.name} block {index} raised "
                f"{type(error).__name__}: {error}\n\n{code}"
            )
        if output is not None:
            assert printed.getvalue() == output, f"{path.name} block {index}"
        executed += 1

    assert executed, f"{path.name}: every python snippet was skipped"


def test_the_readme_counts_the_references_as_the_report_does():
    """The badge and the features name how many classes match what.

    The report names the reference of each class, and the table of the registry says
    which of those of NumPy are formulas. Neither needs TA-Lib, which has no wheel for
    Python 3.15.
    """
    report = (ROOT / "verify" / "CORRECTNESS.md").read_text()
    targets = dict(re.findall(r"^\| (\w+) \| ([^|]+) \| MATCH \|", report, re.M))
    of_numpy = [name for name, target in targets.items() if target == "NumPy"]
    formulas = sum(
        NUMPY_BINDINGS[name].kind is ReferenceKind.REPOSITORY_FORMULA
        for name in of_numpy
    )
    libraries = len(targets) - formulas
    numpy = len(of_numpy) - formulas
    assert f"MATCH: {len(targets)}\n" in report

    readme = " ".join((ROOT / "README.md").read_text().split())
    assert f"correctness-{libraries}_library_%2B_{formulas}_formula-" in readme
    assert (
        f'alt="{libraries} classes match a function of a library, '
        f'{formulas} a formula of this repository"'
    ) in readme
    assert (
        f"All {len(targets)} classes match their reference: {libraries - numpy} match "
        "TA-Lib, Wickra, pandas-ta-classic, or Smart Money Concepts, "
        f"{numpy} match a function of NumPy, and {formulas} match a formula"
    ) in readme


def test_the_install_page_shows_the_example_of_the_readme():
    """One program in Rust and its output: a run of one page checks both."""
    pages = [ROOT / "README.md", ROOT / "INSTALL.md"]
    programs = [
        re.findall(r"```rust\n(.*?)```", page.read_text(), re.S) for page in pages
    ]
    assert [len(program) for program in programs] == [1, 1]
    assert programs[0] == programs[1]
    for page in pages:
        assert (
            "```text\n[NaN, NaN, 11.0, 11.0, 12.0, 13.0]\nSome(14.0)\n```"
            in page.read_text()
        )


def test_the_check_of_the_install_page_prints_what_it_says():
    page = (ROOT / "INSTALL.md").read_text()
    commands = re.findall(
        r'^\.venv/bin/python -c "([^\n]*compute[^\n]*)"\n```\n(.*?)```text\n(.*?)```',
        page,
        re.M | re.S,
    )
    assert len(commands) == 1
    code, between, output = commands[0]
    assert "The first line is `TAG`" in between
    assert "The second line is\nexactly:" in between
    namespace = {}
    printed = io.StringIO()
    with contextlib.redirect_stdout(printed):
        exec(code, namespace)
    tag = f"v{namespace['taflow'].__version__}"
    assert printed.getvalue() == f"{tag}\n{output}"


def test_the_readme_example_shows_its_output():
    outputs = [output for _code, output in examples(ROOT / "README.md")]
    assert outputs == ["[nan nan 11. 11. 12. 13.]\n14.0\n"]


def test_the_adapter_that_the_rules_show_calculates_as_the_one_of_the_package():
    page = ROOT / ".agents/skills/taflow-coding/SKILL.md"
    namespace = {}
    exec(snippets(page)[0], namespace)
    data = base_namespace()
    shown = namespace["PositiveVolumeIndex"]()
    real = data["taflow"].PositiveVolumeIndex()
    for adapter in (shown, real):
        adapter.extend(data["close"], data["volume"]).append(101.0, 5e5)
    np.testing.assert_array_equal(shown.compute(), real.compute())
    assert (shown.value, len(shown)) == (real.value, len(real))
    assert len(shown.reset()) == 0
