"""Each class with a reference of this repository or NumPy equals its formula."""

from __future__ import annotations

import math
import re
import warnings
from pathlib import Path

import numpy as np
import pandas as pd
import pandas_ta_classic as pandas_ta
import pytest
import taflow
from scripts.verification.registry import NUMPY_BINDINGS, NUMPY_DOMAINS
from tests.differential.market_series import input_names
from tests.formulas.formula_checks import CHECKS, Check
from tests.formulas.formula_series import make_series


DOCUMENT = (Path(__file__).parents[2] / "docs/DEFINITIONS.md").read_text()
# Class, what it computes, source, verdict, and the rest of each row.
ROWS = {
    cells[0].strip("| `"): cells[1:]
    for line in DOCUMENT.splitlines()
    if line.startswith("| `") and len(cells := line.split(" | ")) == 5
}
VERDICTS = r"same|variant|no source|wrong; corrected by `(\w+)(=\"\w+\")?`"

KEYWORDS = {
    found.group(1)
    for _computes, _source, verdict, _others in ROWS.values()
    if (found := re.fullmatch(VERDICTS, verdict)) and found.group(1)
}


def _columns(result: object) -> list[np.ndarray]:
    parts = result if isinstance(result, tuple) else (result,)
    return [np.asarray(part, dtype=np.float64) for part in parts]


def _first_gap(inputs: list[np.ndarray]) -> int:
    """The first bar with an input that is no number, or the number of bars."""
    given = np.logical_and.reduce([np.isfinite(row) for row in inputs])
    return len(given) if given.all() else int(np.argmin(given))


def _differences(
    check: Check, got: np.ndarray, wanted: np.ndarray, gap: int
) -> np.ndarray:
    """The bars where a class and its formula differ.

    From the first missing input on, a class may have no result where the formula
    has one. What it gives while the input is missing is no part of a definition;
    `docs/STREAMING.md` and `tests/differential` say it.
    """
    same = np.isclose(got, wanted, check.rtol, check.atol, equal_nan=True)
    if check.forgets:
        same[gap:] |= np.isnan(got[gap:]) | np.isnan(wanted[gap:])
    else:
        same[gap:] = True
    return np.flatnonzero(~same)


@pytest.mark.parametrize("name", CHECKS)
def test_the_class_equals_its_formula(name: str) -> None:
    check, cls = CHECKS[name], getattr(taflow, name)
    failures = []
    has_number = False
    for data, inputs in make_series(input_names(cls, NUMPY_DOMAINS[name])).items():
        if data in check.left_out:
            continue
        gap = _first_gap(inputs)
        for parameters in check.parameters:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", FutureWarning)
                state = cls(**parameters)
            got = _columns(state.extend(*inputs).compute())
            wanted = _columns(
                check.formula(*[row.tolist() for row in inputs], **parameters)
            )
            assert len(got) == len(wanted), f"{name} has {len(got)} outputs"
            for output, pair in enumerate(zip(got, wanted, strict=True)):
                bars = _differences(check, *pair, gap)
                has_number |= bool(np.isfinite(pair[1]).any())
                if len(bars):
                    first = int(bars[0])
                    failures.append(
                        f"{data}, {parameters}, output {output}: {len(bars)} bars, "
                        f"the first is {first} with {pair[0][first]!r}, and "
                        f"{pair[1][first]!r} by the formula"
                    )
    assert has_number, "no parameters give a number"
    assert not failures, "\n".join([name, *failures])


@pytest.mark.parametrize("name", ["increasing", "decreasing"])
def test_rising_and_falling_are_those_of_pandas_ta(name: str) -> None:
    cls = {"increasing": taflow.Rising, "decreasing": taflow.Falling}[name]
    for data, (row,) in make_series(["close"]).items():
        gap = _first_gap([row])
        for length in (1, 3, 5, 14):
            if gap <= length:
                continue
            of_library = getattr(pandas_ta, name)(pd.Series(row[:gap]), length)
            got = cls(length).extend(row).compute()[length:gap]
            np.testing.assert_array_equal(got, of_library[length:], data)


def test_every_class_with_such_a_reference_has_a_formula() -> None:
    assert sorted(CHECKS) == sorted(NUMPY_BINDINGS)


def test_every_class_with_such_a_reference_has_a_row() -> None:
    assert sorted(ROWS) == sorted(NUMPY_BINDINGS)


@pytest.mark.parametrize("name", NUMPY_BINDINGS)
def test_a_row_has_a_source_and_a_verdict(name: str) -> None:
    computes, source, verdict, _others = ROWS[name]
    assert computes
    assert re.fullmatch(VERDICTS, verdict)
    linked = re.findall(r"\[([^\]]+)\]", source)
    links = [re.search(rf"^\[{re.escape(x)}\]: https://", DOCUMENT, re.M) for x in linked]
    assert all(links)
    assert (source == "none") == (verdict == "no source")
    assert (source == "none") == (not links)


@pytest.mark.parametrize("name", CHECKS)
def test_a_default_is_wrong_where_the_row_says_so(name: str) -> None:
    """The defaults of a class are its formula, unless a keyword corrects them."""
    check, cls = CHECKS[name], getattr(taflow, name)
    keyword = re.fullmatch(VERDICTS, ROWS[name][2]).group(1)
    with_keyword = {key for chosen in check.parameters for key in chosen}
    if keyword is None:
        # The formula has the defaults of the class, so `{}` compares both.
        assert not with_keyword & KEYWORDS
        return
    assert keyword in with_keyword
    corrected = check.parameters[0]
    others = {key: value for key, value in corrected.items() if key != keyword}
    differs = False
    for data, inputs in make_series(input_names(cls, NUMPY_DOMAINS[name])).items():
        if data in check.left_out:
            continue
        with pytest.warns(FutureWarning, match=keyword):
            default = _columns(cls(**others).extend(*inputs).compute())
        wanted = _columns(check.formula(*[row.tolist() for row in inputs], **corrected))
        gap = _first_gap(inputs)
        differs |= any(
            len(_differences(check, *pair, gap)) for pair in zip(default, wanted, strict=True)
        )
    assert differs


def test_a_difference_is_noticed() -> None:
    check = CHECKS["Lag"]
    row = np.array([1.0, 2.0, 3.0, math.nan, 5.0])
    for bar in (0, 2, 4):
        other = row.copy()
        other[bar] += 1e-3
        assert _differences(check, other, row, gap=3).tolist() == [bar]
    missing = np.full(5, math.nan)
    assert _differences(check, missing, row, gap=3).tolist() == [0, 1, 2]
