"""Every comparison of the suite, by class, and the known failures among them.

A *subject* is a class of `taflow.indicators`, or a class of `taflow.metrics`
with the kind of input it takes, such as `SharpeRatio.from_equity`. A *case*
is one check of a subject on one series with one choice of parameters.
"""

from __future__ import annotations

import hashlib
from functools import cache, partial
from pathlib import Path
from typing import NamedTuple

import indicator_paths
import metric_paths
import seeds
import taflow.indicators
import taflow.metrics
import talib_paths
from bit_comparison import Part

from scripts.verification.registry import build_registry

# These have no `extend` and no history, so rule R1 says nothing about them.
# `test_completeness.py` tests what they have.
NOT_A_SERIES = ("ActiveZoneList",)
# Long series are there for what a short one never reaches, once per class.
ONCE = ("long", "candles", "after-nan", "after-infinity", "after-spike")
# An equity has a value before its first return, and none after a total loss;
# a missing equity takes two returns away. There the two inputs do not match.
UNEQUAL = ("ruin", "nan", "nan-start", "infinity")
KNOWN_FAILURES = Path(__file__).with_name("known_failures.txt")
EVERY = "*"
SPECS = {spec.cls.__name__: spec for spec in build_registry().values()}


class Case(NamedTuple):
    check: str
    data: str
    parameters: str


class Known(NamedTuple):
    """One line of the known failures."""

    subject: str
    checks: tuple[str, ...]
    data: tuple[str, ...]
    parameters: tuple[str, ...]
    pin: str
    reason: str

    def covers(self, case: Case) -> bool:
        """Tell whether a case is on this line.

        Another seed draws other prices and parameters. The line then stands
        for its class and check, so that only new differences are reported.
        """
        if case.check not in self.checks:
            return False
        if seeds.ACTIVE != seeds.SEED:
            return True
        return (self.data == (EVERY,) or case.data in self.data) and (
            self.parameters == (EVERY,) or case.parameters in self.parameters
        )


# All that differs in each case: nothing, when the class is right.
Outcomes = dict[Case, list[Part]]
# How many cases each subject had, for the last line of the pytest output.
COMPARED: dict[tuple[str, str], int] = {}


def read_known() -> list[Known]:
    """Read the lines `class | checks | data | parameters | pin | reason`."""
    known = []
    for line in KNOWN_FAILURES.read_text("utf-8").splitlines():
        if line.strip() and not line.startswith("#"):
            subject, *names, pin, reason = (
                part.strip() for part in line.split("|")
            )
            checks, data, parameters = (tuple(n.split()) for n in names)
            known.append(Known(subject, checks, data, parameters, pin, reason))
    return known


KNOWN = read_known()


def pin_of(outcomes: Outcomes) -> str:
    """Return the pin of some cases: how many values differ, and a digest.

    The digest is made of each case, each part that differs, its bars and what
    both sides have there.
    """
    digest, values = hashlib.sha256(), 0
    for case in sorted(case for case, found in outcomes.items() if found):
        for part in outcomes[case]:
            # A part without bars, such as a length, is all in its text.
            text = "" if len(part.bars) else part.text
            head = (*case, part.place, text, str(part.bars.shape))
            digest.update("|".join(head).encode())
            for table in (part.bars, part.left, part.right):
                digest.update(table.astype("<i8").tobytes())
            values += max(1, len(part.bars))
    return f"{values}:{digest.hexdigest()[:10]}"


def indicator_subjects() -> list[str]:
    names = taflow.indicators.__all__
    return [name for name in names if name not in NOT_A_SERIES]


def talib_subjects() -> list[str]:
    return [name for name, spec in SPECS.items() if spec.talib_name]


def metric_subjects() -> list[str]:
    return [
        f"{name}.{method}"
        for name in taflow.metrics.__all__
        for method in metric_paths.methods(getattr(taflow.metrics, name))
    ]


@cache
def indicator_outcomes(name: str) -> Outcomes:
    """Run every case of rule R1 for an indicator.

    At last, some output must change on some series, with the defaults and
    with some choice of small periods.
    """
    cls = getattr(taflow.indicators, name)
    domain = SPECS[name].domain if name in SPECS else "prices"
    series = indicator_paths.make_series(cls, domain)
    choices = indicator_paths.make_parameters(cls)
    outcomes = {}
    for choice, parameters in choices.items():
        if not indicator_paths.accepted(cls, parameters):
            continue
        for data, inputs in series.items():
            if data in ONCE and choice != "default":
                continue
            found = indicator_paths.run(cls, parameters, inputs)
            for check, difference in found.items():
                outcomes[Case(check, data, choice)] = difference
    small = [
        parameters
        for choice, parameters in choices.items()
        if choice.startswith(("together", "apart"))
        and indicator_paths.accepted(cls, parameters)
    ]
    for choice, parameters in (("default", [{}]), ("small", small)):
        # `small` is empty for a class without any number to set.
        if parameters or any(c.startswith("together") for c in choices):
            outcomes[Case(indicator_paths.VARIES, "any", choice)] = (
                indicator_paths.varies(cls, parameters, series)
            )
    COMPARED["indicator", name] = len(outcomes)
    return outcomes


@cache
def talib_outcomes(name: str) -> Outcomes:
    """Run every case of rule R5 for a class that TA-Lib has too."""
    spec = SPECS[name]
    outcomes = {}
    series = talib_paths.make_series(spec)
    for choice, parameters in talib_paths.make_parameters(spec).items():
        for data, inputs in series.items():
            found = talib_paths.run(spec, parameters, inputs)
            for check, difference in found.items():
                outcomes[Case(check, data, choice)] = difference
    COMPARED["talib", name] = len(outcomes)
    return outcomes


@cache
def metric_outcomes(name: str) -> Outcomes:
    """Run every case of a metric with one kind of input."""
    class_name, method = name.split(".")
    cls = getattr(taflow.metrics, class_name)
    paired = metric_paths.is_paired(cls, method)
    series = metric_paths.make_series(method, paired)
    twin = method == "from_equity" and hasattr(cls, "from_returns")
    returns = metric_paths.make_series("from_returns", paired)
    outcomes = {}
    for choice, parameters in metric_paths.make_parameters(cls).items():

        def make() -> object:
            if class_name == metric_paths.PIPELINE:
                return metric_paths.make_pipeline(method)
            return cls(**parameters)

        for data, inputs in series.items():
            found = metric_paths.run(make, method, inputs)
            if twin and data not in UNEQUAL:
                found["equity"] = metric_paths.compare_equity(
                    make,
                    inputs,
                    returns[data],
                    partial(
                        metric_paths.rounding,
                        class_name,
                        parameters,
                        returns[data],
                    ),
                )
            for check, difference in found.items():
                outcomes[Case(check, data, choice)] = difference
    COMPARED["metric", name] = len(outcomes)
    return outcomes


def outcomes_of(known: Known) -> Outcomes:
    """Return the cases of the subject of a line; none if nothing has it."""
    if known.subject in metric_subjects():
        return metric_outcomes(known.subject)
    outcomes = {}
    if known.subject in indicator_subjects():
        outcomes |= indicator_outcomes(known.subject)
    if known.subject in talib_subjects():
        outcomes |= talib_outcomes(known.subject)
    return outcomes


def new_differences(name: str, outcomes: Outcomes) -> list[str]:
    """Return the differences of a subject that no line stands for."""
    lines = [known for known in KNOWN if known.subject == name]
    return [
        f"{name} | {case.check} | {case.data} | {case.parameters}: {found[0]}"
        for case, found in outcomes.items()
        if found and not any(known.covers(case) for known in lines)
    ]
