"""Every indicator class gives the outputs that it gave in 0.1.2."""

import warnings

import golden_outputs
import numpy as np
import pytest
import python_interface
import regenerate
from golden_outputs import compare_outputs, judge

import taflow.indicators

MANIFEST, ARRAYS = golden_outputs.load_archive()
INTENDED = golden_outputs.load_intended_changes()


@pytest.mark.parametrize("name", sorted(MANIFEST["classes"]))
def test_the_outputs_are_those_of_0_1_2(name):
    differences = golden_outputs.check_class(name, MANIFEST, ARRAYS)
    reason = judge(name, differences, INTENDED)
    assert reason is None, f"{name}: {reason}"


def test_every_indicator_class_is_in_the_archive():
    interface = python_interface.load_interface(regenerate.PYTHON_API)
    classes = python_interface.indicator_classes(interface)
    assert set(MANIFEST["classes"]) == classes
    assert len(classes) >= 394


def says_something(name):
    """Tell whether one output of a class holds two different numbers."""
    keys = MANIFEST["classes"][name]["outputs"]
    outputs = [ARRAYS[f"output/{name}/{key}"] for key in keys]
    return any(np.unique(o[o == o]).size > 1 for o in outputs)


def test_every_class_gives_a_signal_on_the_series():
    """A class that always returned one constant would pass otherwise."""
    silent = [n for n in MANIFEST["classes"] if not says_something(n)]
    assert silent == []


def test_the_series_is_a_clean_market():
    series = {k[6:]: v for k, v in ARRAYS.items() if k.startswith("input/")}
    assert all(np.isfinite(values).all() for values in series.values())
    opened, high, low, close = (
        series[key] for key in ("open", "high", "low", "close")
    )
    assert (high >= np.maximum(opened, close)).all()
    assert (low <= np.minimum(opened, close)).all()
    assert (low > 0).all()


def test_the_talib_classes_are_in_the_archive():
    assert set(MANIFEST["talib"]) <= set(MANIFEST["classes"])
    assert len(MANIFEST["talib"]) >= 150


def test_every_intended_change_names_a_class_and_its_issue():
    assert set(INTENDED) <= set(MANIFEST["classes"])
    for issue in INTENDED.values():
        assert issue.startswith("https://github.com/kimnt93/taflow/issues/")


def test_only_another_architecture_gets_a_tolerance(monkeypatch):
    monkeypatch.setattr("platform.machine", lambda: "x86_64")
    tolerated = {
        name
        for name in MANIFEST["classes"]
        if golden_outputs.tolerance_of(name)
    }
    assert tolerated == set(golden_outputs.LIBRARY_ROUNDING)
    assert tolerated.isdisjoint(MANIFEST["talib"])
    monkeypatch.setattr("platform.machine", lambda: "arm64")
    for name in MANIFEST["classes"]:
        assert golden_outputs.tolerance_of(name)


def test_the_comparison_on_this_computer_is_stated():
    if not golden_outputs.same_architecture():
        warnings.warn(
            "the outputs of 0.1.2 come from x86-64; this computer compares "
            f"them with a tolerance: {golden_outputs.OTHER_ARCHITECTURE}",
            stacklevel=1,
        )


TOLERANCE = golden_outputs.OTHER_ARCHITECTURE
OLD = {"0": np.array([np.nan, 1.0, 2.0, 0.0])}


@pytest.mark.parametrize(
    ("new", "expected"),
    [
        pytest.param(
            {"0": np.array([np.nan, 1.0, np.nextafter(2.0, 3.0), 0.0])},
            "1 of 4 values differ, first at 2",
            id="last bit",
        ),
        pytest.param(
            {"0": np.array([np.nan, 1.0, 2.0, -0.0])},
            "1 of 4 values differ, first at 3",
            id="sign of zero",
        ),
        pytest.param(
            {"0": np.array([np.nan, np.nan, 2.0, 0.0])},
            "NaN places differ, first at 1",
            id="longer warm-up",
        ),
        pytest.param(
            {"0": OLD["0"].astype(np.float32)},
            "dtype was float64, is float32",
            id="dtype",
        ),
        pytest.param(
            {"0": OLD["0"][:3]}, "shape was (4,), is (3,)", id="shape"
        ),
        pytest.param(
            {"0": OLD["0"], "1": OLD["0"]},
            "outputs were ['0'], are ['0', '1']",
            id="output added",
        ),
    ],
)
def test_a_changed_output_is_found(new, expected):
    (difference,) = compare_outputs(OLD, new, None)
    assert expected in difference


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ((OLD["0"], OLD["0"]), (OLD["0"], OLD["0"].tolist())),
        ({"up": OLD["0"]}, {"up": OLD["0"].tolist()}),
        ((OLD["0"], OLD["0"]), [OLD["0"], OLD["0"]]),
    ],
    ids=["list in a tuple", "list in a dict", "list for a tuple"],
)
def test_a_list_in_place_of_an_array_is_found(monkeypatch, old, new):
    class Bands:
        def extend(self):
            return self

    monkeypatch.setattr(taflow.indicators, "Bands", Bands, raising=False)
    returns = []
    for result in (old, new):
        Bands.compute = lambda self, result=result: result
        returns.append(golden_outputs.run_class("Bands", {}, [])[0])
    assert returns[0] != returns[1]


def test_equal_bits_pass_whatever_the_nan_holds():
    new = {"0": OLD["0"].copy()}
    new["0"][0] = -np.nan
    assert new["0"].tobytes() != OLD["0"].tobytes()
    assert compare_outputs(OLD, new, None) == []


def test_the_tolerance_forgives_rounding_only():
    near = {"0": OLD["0"] * (1 + 1e-12)}
    far = {"0": OLD["0"] * (1 + 1e-6)}
    late = {"0": np.array([np.nan, np.nan, 2.0, 0.0])}
    assert compare_outputs(OLD, near, TOLERANCE) == []
    assert compare_outputs(OLD, far, TOLERANCE)
    assert compare_outputs(OLD, late, TOLERANCE)
    flags = {"0": np.array([0, 100])}
    assert compare_outputs(flags, {"0": np.array([0, 99])}, TOLERANCE)


def test_an_intended_change_must_stay_one():
    listed = {"Average": "issue 1"}
    assert judge("Average", ["output 0: ..."], listed) is None
    assert judge("Average", ["output 0: ..."], {}) == "output 0: ..."
    assert judge("Average", [], {}) is None
    assert "no longer differ" in judge("Average", [], listed)


def test_the_generator_refuses_a_changed_output():
    arrays = dict(ARRAYS)
    key = "output/SimpleMovingAverage/0"
    arrays[key] = arrays[key] + 1.0
    with pytest.raises(regenerate.Refused, match="SimpleMovingAverage"):
        regenerate.updated_archive(MANIFEST, arrays, set())


class NewAverage(taflow.indicators.SimpleMovingAverage):
    """A class that a later version adds, with an input of its own."""

    def extend(self, funding_rate):
        return super().extend(funding_rate)


@pytest.mark.parametrize("added", [False, True], ids=["same", "new class"])
def test_the_generator_adds_a_class_and_keeps_the_rest(monkeypatch, added):
    if added:
        monkeypatch.setattr(
            taflow.indicators, "NewAverage", NewAverage, raising=False
        )
    name = "SimpleMovingAverage"
    manifest = {
        "classes": {k: v for k, v in MANIFEST["classes"].items() if k != name},
        "talib": [k for k in MANIFEST["talib"] if k != name],
    }
    arrays = {k: v for k, v in ARRAYS.items() if f"/{name}/" not in k}
    new_manifest, new_arrays = regenerate.updated_archive(
        manifest, arrays, set(MANIFEST["classes"])
    )
    assert new_manifest["talib"] == MANIFEST["talib"]
    assert new_manifest["classes"] == MANIFEST["classes"]
    assert set(new_arrays) == set(ARRAYS)
    for key, values in new_arrays.items():
        assert compare_outputs({key: ARRAYS[key]}, {key: values}, None) == []


def test_a_class_with_an_unknown_input_is_refused_by_name(monkeypatch):
    monkeypatch.setattr(
        taflow.indicators, "NewAverage", NewAverage, raising=False
    )
    with pytest.raises(regenerate.Refused, match="NewAverage.*funding_rate"):
        regenerate.updated_archive(MANIFEST, ARRAYS, {"NewAverage"})
