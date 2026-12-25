"""Rules R1 and R5 for every class, and the known failures of both."""

from __future__ import annotations

import pytest
import seeds
import suite
from bit_comparison import Difference
from suite import Known, Outcomes

# A broken class differs in most of its cases; the first ones say enough.
SHOWN = 20


def _expect_no_new_difference(name: str, outcomes: Outcomes) -> None:
    new = suite.new_differences(name, outcomes)
    if new:
        raise Difference(
            f"seed {seeds.ACTIVE}, {len(new)} of {len(outcomes)} cases:\n"
            + "\n".join(new[:SHOWN])
        )


@pytest.mark.parametrize("name", suite.indicator_subjects())
def test_indicator_is_the_same_on_every_way(name: str) -> None:
    _expect_no_new_difference(name, suite.indicator_outcomes(name))


@pytest.mark.parametrize("name", suite.talib_subjects())
def test_indicator_equals_talib(name: str) -> None:
    _expect_no_new_difference(name, suite.talib_outcomes(name))


@pytest.mark.parametrize("name", suite.metric_subjects())
def test_metric_is_the_same_on_every_way(name: str) -> None:
    _expect_no_new_difference(name, suite.metric_outcomes(name))


def expect_known(known: Known, outcomes: Outcomes) -> None:
    """Raise `Difference` when the line is exactly right.

    That error is the only one that the expected failure accepts. A line that
    names nothing, or a case that is equal, ends in another error.
    """
    covered = {
        case: found for case, found in outcomes.items() if known.covers(case)
    }
    for kind, names in (
        ("check", known.checks),
        ("data", known.data),
        ("parameters", known.parameters),
    ):
        exist = {getattr(case, kind) for case in covered} | {suite.EVERY}
        if not covered or (
            seeds.ACTIVE == seeds.SEED and not exist.issuperset(names)
        ):
            pytest.fail(f"the line names {kind} that the class does not have")
    failing = {case: found for case, found in covered.items() if found}
    if failing and len(failing) < len(covered) and seeds.ACTIVE == seeds.SEED:
        equal = [" | ".join(case) for case in covered if case not in failing]
        pytest.fail(
            "the line covers cases that pass:\n" + "\n".join(equal[:SHOWN])
        )
    if not failing:
        return
    parts = [
        f"{' | '.join(case)}: {part}"
        for case, found in failing.items()
        for part in found
    ]
    pin = suite.pin_of(failing)
    if seeds.ACTIVE == seeds.SEED and pin != known.pin:
        pytest.fail(
            "the class differs in another way than when this line was "
            f"written. Its pin is {known.pin}, now it would be {pin}. Find "
            "the cause before you write the new one: README.md says how. "
            f"All {len(parts)} parts that differ now:\n"
            + "\n".join(parts[:SHOWN])
        )
    raise Difference(parts[0])


@pytest.mark.parametrize(
    "known",
    [
        pytest.param(
            known,
            id=" ".join((known.subject, *known.checks, *known.data)),
            marks=pytest.mark.xfail(
                strict=seeds.ACTIVE == seeds.SEED,
                raises=Difference,
                reason=known.reason,
            ),
        )
        for known in suite.KNOWN
    ],
)
def test_known_failure_still_fails(known: Known) -> None:
    expect_known(known, suite.outcomes_of(known))


def test_no_case_is_on_two_lines() -> None:
    if seeds.ACTIVE != seeds.SEED:
        pytest.skip("a line stands for a whole check with another seed")
    twice = [
        f"{first.subject} | {' | '.join(case)}"
        for place, first in enumerate(suite.KNOWN)
        for second in suite.KNOWN[place + 1 :]
        if first.subject == second.subject
        for case in suite.outcomes_of(first)
        if first.covers(case) and second.covers(case)
    ]
    assert not twice
