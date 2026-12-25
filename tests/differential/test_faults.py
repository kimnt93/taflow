"""The suite notices a planted fault: a check that never fails proves nothing.

Each class below is a moving sum with one fault. The first one has none.
"""

from __future__ import annotations

import indicator_paths
import numpy as np
import pytest
import suite
import taflow
from bit_comparison import Difference
from suite import Case, Known
from test_differential import expect_known


class Right:
    """Two outputs with the lifecycle of an indicator."""

    def __init__(self, timeperiod: int = 5) -> None:
        self._state = taflow.RollingSum(timeperiod)

    def extend(self, close: np.ndarray) -> Right:
        self._state.extend(close)
        return self

    def append(self, close: float) -> Right:
        self._state.append(close)
        return self

    def reset(self) -> Right:
        self._state.reset()
        return self

    @property
    def value(self) -> tuple[float, ...] | None:
        value = self._state.value
        return None if value is None else (value, -value)

    def compute(self) -> tuple[np.ndarray, ...]:
        rows = self._state.compute().copy()
        return rows, -rows

    def __len__(self) -> int:
        return len(self._state)


class OneBitInAChunk(Right):
    def compute(self) -> tuple[np.ndarray, ...]:
        rows, other = super().compute()
        if self._calls > 1 and len(rows) > 9:
            rows[9] = np.nextafter(rows[9], np.inf)
        return rows, other

    _calls = 0

    def extend(self, close: np.ndarray) -> Right:
        self._calls += len(close) > 0
        return super().extend(close)

    def reset(self) -> Right:
        self._calls = 0
        return super().reset()


class MovedNaN(Right):
    _ticked = False

    def append(self, close: float) -> Right:
        self._ticked = True
        return super().append(close)

    def reset(self) -> Right:
        self._ticked = False
        return super().reset()

    def compute(self) -> tuple[np.ndarray, ...]:
        rows, other = super().compute()
        if self._ticked and len(rows) > 9:
            rows[9] = np.nan
        return rows, other


class LostOutput(MovedNaN):
    def compute(self) -> tuple[np.ndarray, ...]:
        both = Right.compute(self)
        return both[:1] if self._ticked else both


class OtherValue(Right):
    @property
    def value(self) -> tuple[float, ...] | None:
        value = super().value
        return None if value is None else (value[0], abs(value[1]))


class KeepsStateOnReset(Right):
    def reset(self) -> Right:
        return self


@pytest.mark.parametrize(
    ("cls", "checks", "message"),
    [
        (Right, set(), ""),
        (OneBitInAChunk, {"chunks"}, "output 0: values differ: 1 of 320"),
        (MovedNaN, {"append"}, "output 0: NaN places differ: 1 of 320"),
        (LostOutput, {"append"}, "1 and 2 output arrays"),
        (OtherValue, {"value"}, "output 1: values differ"),
        (KeepsStateOnReset, {"replay"}, "length 320 of 0"),
    ],
)
def test_a_fault_is_noticed(cls: type, checks: set[str], message: str) -> None:
    inputs = indicator_paths.make_series(cls, "prices")["random"]
    found = indicator_paths.run(cls, {}, inputs)
    differences = {check: text for check, text in found.items() if text}
    assert differences.keys() == checks
    assert all(message in text for text in differences.values())


LINE = Known("Any", ("append",), ("nan",), ("*",), "a reason")
EQUAL = {Case("append", "random", "default"): None}
DIFFERS = {Case("append", "nan", "default"): "values differ"}
PASSES = {Case("append", "nan", "short"): None}


def test_a_right_line_raises_the_accepted_error() -> None:
    with pytest.raises(Difference, match="values differ"):
        expect_known(LINE, EQUAL | DIFFERS)


@pytest.mark.parametrize(
    ("line", "outcomes", "message"),
    [
        (LINE, {}, "does not have"),
        (LINE, EQUAL, "does not have"),
        (LINE._replace(data=("nan", "ties")), DIFFERS, "does not have"),
        (LINE._replace(checks=("append", "x")), DIFFERS, "does not have"),
        (LINE, DIFFERS | PASSES, "cases that pass"),
    ],
)
def test_a_wrong_line_raises_another_error(
    line: Known,
    outcomes: suite.Outcomes,
    message: str,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr("seeds.ACTIVE", suite.seeds.SEED)
    with pytest.raises(pytest.fail.Exception, match=message):
        expect_known(line, outcomes)


def test_a_repaired_class_ends_without_an_error() -> None:
    """A strict expected failure then fails, so the line has to go."""
    expect_known(LINE, PASSES)
