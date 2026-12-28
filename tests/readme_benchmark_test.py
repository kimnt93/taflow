"""The benchmark of the README: its comparisons are fair, and its table is whole."""

import importlib.util
import os
import re
from pathlib import Path
from unittest import mock

import numpy as np
import pytest
import talib

ROOT = Path(__file__).resolve().parent.parent


def load_script():
    path = ROOT / "benches/readme_benchmark.py"
    spec = importlib.util.spec_from_file_location("readme_benchmark", path)
    module = importlib.util.module_from_spec(spec)
    # The script limits the threads of the libraries; the other tests keep theirs.
    with mock.patch.dict(os.environ):
        spec.loader.exec_module(module)
    return module


benchmark = load_script()


def readme_rows():
    text = (ROOT / "README.md").read_text(encoding="utf-8")
    section = text.partition("\n## Benchmark\n")[2].partition("\n## ")[0]
    rows = [
        [cell.strip() for cell in line.strip("|").split("|")]
        for line in section.splitlines()
        if line.startswith("|")
    ]
    return section, rows[0], rows[2:]


def test_every_library_gives_the_numbers_that_are_compared():
    assert benchmark.check(sizes=(1_000,)) <= benchmark.RELATIVE_TOLERANCE


def test_another_number_stops_the_benchmark():
    name = "SimpleMovingAverage(20)"

    def wrong(high, low, close):
        values = talib.SMA(close, 20)
        values[-1] *= 1 + 1e-6
        return values

    with mock.patch.dict(benchmark.INDICATORS[name], {"TA-Lib": wrong}):
        with pytest.raises(AssertionError, match="differs by"):
            benchmark.check(sizes=(1_000,))
    with mock.patch.dict(
        benchmark.INDICATORS[name], {"TA-Lib": lambda h, l, c: np.nan_to_num(c)}
    ):
        with pytest.raises(AssertionError, match="another warm-up"):
            benchmark.check(sizes=(1_000,))


def test_the_readme_shows_every_indicator_and_library():
    _section, head, rows = readme_rows()
    assert head == ["Indicator", "Bars", *benchmark.LIBRARIES]
    wanted = [
        (f"`{indicator.partition('(')[0]}`", f"{size:,}", set(calls))
        for indicator, calls in benchmark.INDICATORS.items()
        for size in benchmark.SIZES
    ]
    shown = [
        (
            row[0],
            row[1],
            {name for name, cell in zip(benchmark.LIBRARIES, row[2:]) if cell != "-"},
        )
        for row in rows
    ]
    assert shown == wanted


def test_the_readme_marks_and_counts_where_taflow_is_slower():
    section, _head, rows = readme_rows()
    slower = others = 0
    for row in rows:
        ours, *theirs = [cell for cell in row[2:]]
        own = float(ours.replace(",", ""))
        for cell in theirs:
            if cell == "-":
                continue
            others += 1
            value = float(cell.strip("*").replace(",", ""))
            slower += cell.startswith("**")
            # Two rounded numbers can be equal.
            assert value <= own if cell.startswith("**") else value >= own, row
    found = re.search(r"slower in (\d+) of the (\d+) comparisons", section)
    assert found and (int(found[1]), int(found[2])) == (slower, others)
