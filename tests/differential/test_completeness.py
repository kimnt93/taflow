"""No class of the package is outside the suite, and none is there for show."""

from __future__ import annotations

import importlib
import inspect
import pkgutil
from types import ModuleType

import metric_paths
import numpy as np
import pytest
import seeds
import suite
import taflow
import taflow.indicators
import taflow.metrics
import talib_paths
from bit_comparison import compare


def _public_classes(package: ModuleType) -> set[str]:
    """Return the public classes with a result, from the files themselves.

    A class that was lost from `__all__` is still found here.
    """
    found = set()
    for module in pkgutil.walk_packages(
        package.__path__, f"{package.__name__}."
    ):
        for name, item in vars(importlib.import_module(module.name)).items():
            if (
                inspect.isclass(item)
                and item.__module__ == module.name
                and not name.startswith("_")
                and hasattr(item, "append")
                and hasattr(item, "compute")
                and (not module.name.rpartition(".")[2].startswith("_"))
            ):
                found.add(name)
    return found


def test_every_indicator_is_tested() -> None:
    tested = set(suite.indicator_subjects())
    assert _public_classes(taflow.indicators) == tested
    assert set(suite.SPECS) == tested
    exported = {
        name
        for name in taflow.__all__
        if inspect.isclass(getattr(taflow, name))
    }
    assert exported == tested | set(suite.NOT_A_SERIES)


def test_every_metric_and_kind_of_input_is_tested() -> None:
    tested = {name.split(".")[0] for name in suite.metric_subjects()}
    assert _public_classes(taflow.metrics) == tested
    assert set(taflow.metrics.__all__) == tested
    whole = [
        name
        for name in tested
        if hasattr(getattr(taflow.metrics, name), metric_paths.WHOLE_ONLY)
    ]
    # Tested below.
    assert whole == ["EffectiveNumberOfBets"]


def test_every_talib_function_is_tested() -> None:
    mapped = {suite.SPECS[name].talib_name for name in suite.talib_subjects()}
    assert mapped == set(talib_paths.talib.get_functions())
    assert len(mapped) == 161


def test_every_candle_pattern_occurs() -> None:
    silent = []
    for name in suite.talib_subjects():
        spec = suite.SPECS[name]
        series = talib_paths.make_series(spec)
        if spec.talib_name.startswith("CDL"):
            function = getattr(talib_paths.talib, spec.talib_name)
            if not function(*series["candles"]).any():
                silent.append(name)
    assert not silent


@pytest.mark.parametrize("name", suite.metric_subjects())
def test_metric_gives_a_number(name: str) -> None:
    class_name, method = name.split(".")
    cls = getattr(taflow.metrics, class_name)
    if class_name == metric_paths.PIPELINE:
        state = metric_paths.make_pipeline(method)
    else:
        state = cls(**metric_paths.make_parameters(cls)["default"])
    paired = metric_paths.is_paired(cls, method)
    inputs = metric_paths.make_series(method, paired)["random"]
    result = metric_paths.start(state, method, inputs).compute()
    values = result.values() if isinstance(result, dict) else [result]
    assert len(values) > 0
    assert None not in values


@pytest.mark.parametrize("step", ["advance", "advance_flags"])
def test_active_zone_list_replays(step: str) -> None:
    """It holds zones and no history: the calls and `reset` are all it has."""
    rng = seeds.generator("zones")
    calls = [
        (100.0 + 5.0 * rng.random(3), int(rng.integers(0, 4)))
        for _ in range(300)
    ]

    def play(zones: taflow.ActiveZoneList) -> list[tuple[np.ndarray, ...]]:
        results = []
        for (price, top, bottom), flags in calls:
            added = zones.add(max(top, bottom), min(top, bottom), flags)
            taken = getattr(zones, step)(price, max_age=20)
            results.append(
                (np.array(added), np.asarray(taken), np.array(len(zones)))
            )
        return results

    zones = taflow.ActiveZoneList(capacity=8)
    first = play(zones)
    assert any(taken.any() for _added, taken, _size in first)
    assert len(zones.reset()) == 0
    for left, right in zip(play(zones), first, strict=True):
        assert not compare(left, right)


def test_effective_number_of_bets_replays_a_matrix() -> None:
    """One portfolio with its covariance is one observation, not a series."""
    rng = seeds.generator("covariance")
    factors = rng.random((40, 4))
    covariance = factors.T @ factors / 40.0
    weights = np.full(4, 0.25)
    cls = taflow.metrics.EffectiveNumberOfBets
    state = cls().from_weights_and_covariance(weights, covariance)
    first = state.compute()
    assert 1.0 <= first <= 4.0
    state.reset()
    again = state.from_weights_and_covariance(weights, covariance).compute()
    assert again == first
    assert (
        cls().from_weights_and_covariance(weights, covariance).compute()
        == first
    )
