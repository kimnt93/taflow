"""What the registry compares with, and how `correctness.py` compares."""

from __future__ import annotations

from operator import attrgetter
from typing import Any

import numpy as np
import pytest
import suite
import wickra

from scripts.verification import correctness
from scripts.verification.registry import (
    NUMPY_BINDINGS,
    WICKRA_BINDINGS,
    ReferenceKind,
    Spec,
)

SPECS = [pytest.param(spec, id=name) for name, spec in suite.SPECS.items()]


@pytest.mark.parametrize("spec", SPECS)
def test_reference_states_its_kind(spec: Spec) -> None:
    assert spec.oracle_name
    assert isinstance(spec.oracle_kind, ReferenceKind)


def _is_in_numpy(name: str) -> bool:
    try:
        attrgetter(name.removeprefix("numpy."))(np)
    except AttributeError:
        return False
    return name.startswith("numpy.")


@pytest.mark.parametrize("name", NUMPY_BINDINGS)
def test_only_a_function_of_numpy_counts_as_numpy(name: str) -> None:
    binding = NUMPY_BINDINGS[name]
    external = binding.kind is ReferenceKind.EXTERNAL_LIBRARY
    assert external == _is_in_numpy(binding.name)


@pytest.mark.parametrize(
    "spec", [p for p in SPECS if p.values[0].numpy is None]
)
def test_reference_outside_numpy_is_a_library(spec: Spec) -> None:
    assert spec.oracle_kind is ReferenceKind.EXTERNAL_LIBRARY


def test_wickra_has_every_function_that_the_registry_names() -> None:
    names = {binding.name for binding in WICKRA_BINDINGS.values()}
    assert names <= set(dir(wickra))


ROW = np.array([1.0, np.nan])


@pytest.mark.parametrize(
    ("left", "right", "same"),
    [
        ((ROW, ROW), (ROW, ROW), True),
        ((ROW, ROW), ROW, False),
        (ROW, (ROW, ROW), False),
        ((), ROW, False),
    ],
)
def test_bitwise_equal_counts_the_arrays(
    left: Any, right: Any, same: bool
) -> None:
    assert correctness.bitwise_equal(left, right) is same


class _LosesAnOutput:
    """Two arrays from `extend`, and one value after `append`."""

    value = (1.0,)

    def extend(self, values: np.ndarray) -> _LosesAnOutput:
        return self

    def append(self, value: float) -> _LosesAnOutput:
        return self

    def compute(self) -> tuple[np.ndarray, np.ndarray]:
        return ROW, ROW


def test_continue_series_counts_the_outputs() -> None:
    faulty = Spec(snake="faulty", talib_name=None, cls=_LosesAnOutput)
    with pytest.raises(ValueError, match="1 outputs, extend 2"):
        correctness.continue_series(faulty, [np.arange(4.0)], 2)
