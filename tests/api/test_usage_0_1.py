"""The examples of the 0.1.2 documents run on the current build.

`tests/test_docs_examples.py` runs the documents of today, which change with
the interface. These copies do not change.
"""

import pathlib
import re
import types

import numpy as np
import pandas as pd
import pytest

import taflow

DOCUMENTS = sorted(pathlib.Path(__file__).with_name("usage_0_1").glob("*.md"))
BARS = 500


def python_blocks(path):
    text = path.read_text(encoding="utf-8")
    return re.findall(r"^```python\n(.*?)^```$", text, re.S | re.M)


def reader_names():
    """The names that the documents use without defining them."""
    rng = np.random.default_rng(20260808)
    close = np.cumsum(rng.normal(0, 1, BARS)) + 100.0
    high = close + rng.random(BARS)
    low = close - rng.random(BARS)
    open_ = close + rng.normal(0, 0.2, BARS)
    volume = rng.random(BARS) * 1e6
    frame = pd.DataFrame(
        {"open": open_, "high": high, "low": low, "close": close}
    )
    frame["volume"] = volume
    names = {
        "np": np,
        "taflow": taflow,
        "frame": frame,
        "history": close[:400],
        "next_close": float(close[400]),
        "price": close,
        "volume": volume,
        "sma": taflow.SimpleMovingAverage(timeperiod=10)
        .extend(close)
        .compute(),
        "MyContainer": list,
        "my_container": close.tolist(),
        "live_feed": lambda: [
            types.SimpleNamespace(close=tick) for tick in close[400:]
        ],
        "feeds": {"first": close, "second": high},
        "per_symbol_arrays": [close, high],
        "results": {},
    }
    series = {"open": open_, "high": high, "low": low, "close": close}
    for name, values in series.items():
        names[name] = values
        names[name[0]] = values
        names[f"{name}_history"] = values[:400]
        names[f"{name}_tick"] = float(values[400])
    names["v"] = volume
    for name in (
        "AverageTrueRange",
        "BollingerBands",
        "ExponentialMovingAverage",
        "SimpleMovingAverage",
        "StochasticOscillator",
    ):
        names[name] = getattr(taflow, name)
    return names


@pytest.mark.parametrize(
    "path",
    [path for path in DOCUMENTS if python_blocks(path)],
    ids=lambda path: path.stem,
)
def test_the_examples_of_0_1_2_run(path):
    """Run the blocks of one document in order, as a reader does."""
    names = reader_names()
    for number, code in enumerate(python_blocks(path)):
        exec(compile(code, f"{path.name}, block {number}", "exec"), names)


def test_no_example_was_lost():
    assert sum(len(python_blocks(path)) for path in DOCUMENTS) == 38
