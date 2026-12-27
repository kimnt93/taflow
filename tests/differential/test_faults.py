"""The suite notices a planted fault: a check that never fails proves nothing.

Each class below is a moving sum with one fault. The first one has none.
"""

from __future__ import annotations

import dataclasses
import functools
from collections.abc import Callable
from typing import Any

import indicator_paths
import metric_paths
import numpy as np
import pytest
import suite
import taflow
import taflow.indicators
import talib_paths
from bit_comparison import Difference, Part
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
    differences = {check: parts for check, parts in found.items() if parts}
    assert differences.keys() == checks
    assert all(message in str(parts[0]) for parts in differences.values())


EQUAL = {Case("append", "random", "default"): []}
DIFFERS = {Case("append", "nan", "default"): [Part("", "values differ")]}
PASSES = {Case("append", "nan", "short"): []}
PIN = suite.pin_of(DIFFERS)
LINE = Known("Any", ("append",), ("nan",), ("*",), PIN, "a reason")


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
        (LINE._replace(pin="1:0123456789"), DIFFERS, "another way"),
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


class Doubled(MovedNaN):
    """The fault of a line: append gives twice the sum on every tenth bar."""

    def compute(self) -> tuple[np.ndarray, ...]:
        rows, other = Right.compute(self)
        if self._ticked:
            rows[10::10] *= 2.0
            self.change(rows, other)
        return rows, other

    def change(self, rows: np.ndarray, other: np.ndarray) -> None:
        """Do nothing; the classes below have a second fault here."""


class AnotherValue(Doubled):
    def change(self, rows: np.ndarray, other: np.ndarray) -> None:
        rows[20:21] *= 1.001


class AnotherNaN(Doubled):
    def change(self, rows: np.ndarray, other: np.ndarray) -> None:
        rows[20:21] = np.nan


class AnotherSign(Doubled):
    def change(self, rows: np.ndarray, other: np.ndarray) -> None:
        rows[20:21] *= -1.0


class AnotherBar(Doubled):
    def change(self, rows: np.ndarray, other: np.ndarray) -> None:
        rows[21:22] = np.nextafter(rows[21:22], np.inf)


class OneBarLess(Doubled):
    def change(self, rows: np.ndarray, other: np.ndarray) -> None:
        rows[20:21] /= 2.0


class AnotherOutput(Doubled):
    def change(self, rows: np.ndarray, other: np.ndarray) -> None:
        other[20:21] = np.nan


class AnotherPart(Doubled):
    def __len__(self) -> int:
        return super().__len__() + self._ticked


def _append_of(cls: type) -> suite.Outcomes:
    inputs = indicator_paths.make_series(Right, "prices")["random"]
    found = indicator_paths.run(cls, {}, inputs)
    return {Case("append", "random", "default"): found["append"]}


@pytest.mark.parametrize(
    "cls",
    [
        AnotherValue,
        AnotherNaN,
        AnotherSign,
        AnotherBar,
        OneBarLess,
        AnotherOutput,
        AnotherPart,
    ],
)
def test_a_second_fault_in_a_covered_case_is_noticed(
    cls: type, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr("seeds.ACTIVE", suite.seeds.SEED)
    pin = suite.pin_of(_append_of(Doubled))
    line = LINE._replace(data=("random",), pin=pin)
    with pytest.raises(Difference):
        expect_known(line, _append_of(Doubled))
    with pytest.raises(pytest.fail.Exception, match="another way"):
        expect_known(line, _append_of(cls))


def test_a_fault_in_one_split_is_noticed() -> None:
    """Every split is in the pin, not only the first one that differs."""

    class SecondSplit(OneBitInAChunk):
        def compute(self) -> tuple[np.ndarray, ...]:
            rows, other = super().compute()
            if self._calls > 2 and len(rows) > 9:
                other[9] = np.nan
            return rows, other

    inputs = indicator_paths.make_series(Right, "prices")["random"]
    one, two = (
        indicator_paths.run(cls, {}, inputs)["chunks"]
        for cls in (OneBitInAChunk, SecondSplit)
    )
    assert str(one[0]) == str(two[0])
    case = Case("chunks", "random", "default")
    assert suite.pin_of({case: one}) != suite.pin_of({case: two})


def _turned(cls: type) -> dict[str, Any]:
    return {"compute": lambda self: -cls.compute(self)}


def _turned_all(cls: type) -> dict[str, Any]:
    def compute(self: Any) -> Any:
        result = cls.compute(self)
        if isinstance(result, tuple):
            return tuple(-output for output in result)
        return -result

    return {"compute": compute}


def _one_signal_lost(cls: type) -> dict[str, Any]:
    def compute(self: Any) -> np.ndarray:
        signals = cls.compute(self).copy()
        signals[np.flatnonzero(signals)[-1:]] = 0
        return signals

    return {"compute": compute}


def _history_lost(cls: type) -> dict[str, Any]:
    @functools.wraps(cls.extend)
    def extend(self: Any, *inputs: np.ndarray) -> Any:
        return cls.extend(self, *inputs) if len(inputs[0]) else self.reset()

    return {"extend": extend}


def _value_doubled(cls: type) -> dict[str, Any]:
    def value(self: Any) -> Any:
        right = cls.value.fget(self)
        if isinstance(right, tuple):
            return tuple(2 * number for number in right)
        return None if right is None else 2 * right

    return {"value": property(value)}


# The faults for the lines of one check, and the series that they need.
PLANTED = (
    ("talib", "random", _turned, suite.talib_outcomes),
    ("talib", "random", _one_signal_lost, suite.talib_outcomes),
    ("empty", suite.EVERY, _history_lost, suite.indicator_outcomes),
    ("value", "random", _value_doubled, suite.indicator_outcomes),
)


@pytest.mark.skipif(
    suite.seeds.ACTIVE != suite.seeds.SEED, reason="another seed has no pins"
)
@pytest.mark.parametrize(
    ("known", "fault", "outcomes"),
    [
        pytest.param(
            known, fault, outcomes, id=f"{known.subject}{fault.__name__}"
        )
        for check, data, fault, outcomes in PLANTED
        for known in suite.KNOWN
        if known.checks == (check,) and data in known.data
    ],
)
def test_a_second_fault_of_a_known_class_is_noticed(
    known: Known,
    fault: Callable[[type], dict[str, Any]],
    outcomes: Any,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """The line alone has to: for some classes no other case shows it."""
    cls = getattr(taflow.indicators, known.subject)
    faulty = type(known.subject, (cls,), fault(cls))
    monkeypatch.setattr(taflow.indicators, known.subject, faulty)
    spec = dataclasses.replace(suite.SPECS[known.subject], cls=faulty)
    monkeypatch.setitem(suite.SPECS, known.subject, spec)
    # A lost signal can be one that TA-Lib does not have either.
    noticed = "another way|cases that pass"
    with pytest.raises(pytest.fail.Exception, match=noticed):
        expect_known(known, outcomes.__wrapped__(known.subject))


# --- Another seed -------------------------------------------------------------

# A seed for each class whose cases are right and differ by more than the tolerance
# of the fixed seed.
WIDER = {
    "AbsolutePriceOscillator": 1,
    "AccumulationDistributionOscillator": 3,
    "StochasticOscillator": 15,
}
ALPHA = 2


def _last_bar_moved(cls: type) -> dict[str, Any]:
    """Move the last bar by a ten-thousandth of the largest result."""

    def compute(self: Any) -> Any:
        result = cls.compute(self)
        outputs = result if isinstance(result, tuple) else (result,)
        for output in outputs[-1:]:
            output[-1] += 1e-4 * np.nanmax(np.abs(output))
        return result

    return {"compute": compute}


@pytest.mark.parametrize("fault", [_turned_all, _last_bar_moved])
@pytest.mark.parametrize("name", WIDER)
def test_a_wider_bound_still_notices_a_fault(
    name: str,
    fault: Callable[[type], dict[str, Any]],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Also one on the last of 5,000 bars, where the bound is the widest."""
    monkeypatch.setattr("seeds.ACTIVE", WIDER[name])
    cls = getattr(taflow.indicators, name)
    right = suite.talib_outcomes.__wrapped__(name)
    assert not suite.new_differences(name, right)
    faulty = type(name, (cls,), fault(cls))
    spec = dataclasses.replace(suite.SPECS[name], cls=faulty)
    monkeypatch.setitem(suite.SPECS, name, spec)
    outcomes = suite.talib_outcomes.__wrapped__(name)
    # Without a move or a volume a result can be all zero, and so is the difference
    # of two averages with one period, or of type 7, which takes no period.
    moving = {
        case: found
        for case, found in outcomes.items()
        if case.check == "talib"
        and case.data not in ("flat", "zero-volume")
        and not case.parameters.startswith(("together", "average-7"))
    }
    assert any(case.data == "long" for case in moving)
    assert not [case for case, found in moving.items() if not found]


def test_the_fixed_seed_has_no_wider_bound(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    for seed, wider in ((suite.seeds.SEED, False), (1, True)):
        monkeypatch.setattr("seeds.ACTIVE", seed)
        for name in suite.talib_subjects():
            spec = suite.SPECS[name]
            inputs = talib_paths.make_series(spec)["random"]
            parameters = talib_paths.make_parameters(spec)["default"]
            bound = talib_paths.rounding(spec, parameters, inputs)
            assert np.any(bound > 0.0) == (wider and name in WIDER)
        returns = metric_paths.make_series("from_returns", True)["spike"]
        for name in ("Alpha", "Beta"):
            bound = metric_paths.rounding(name, {}, returns, 1.0)
            assert (bound > 0.0) == (wider and name == "Alpha")


def test_another_alpha_is_noticed_with_another_seed(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setattr("seeds.ACTIVE", ALPHA)
    cls = taflow.metrics.Alpha
    assert not any(
        suite.metric_outcomes.__wrapped__("Alpha.from_equity").values()
    )

    def from_equity(self: Any, equity: Any, benchmark_equity: Any) -> Any:
        moved = np.array(equity)
        moved[-1:] *= 1.0 + 1e-5
        return cls.from_equity(self, moved, benchmark_equity)

    faulty = type("Alpha", (cls,), {"from_equity": from_equity})
    monkeypatch.setattr(taflow.metrics, "Alpha", faulty)
    outcomes = suite.metric_outcomes.__wrapped__("Alpha.from_equity")
    spike = [
        found
        for case, found in outcomes.items()
        if case.check == "equity" and case.data == "spike"
    ]
    assert spike
    assert all(spike)
