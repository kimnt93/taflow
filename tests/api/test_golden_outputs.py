"""Every indicator class gives the outputs that it gave in 0.1.2."""

import re
import warnings

import golden_outputs
import numpy as np
import pytest
import python_interface
import regenerate
from golden_outputs import compare_outputs, judge

import taflow.indicators

MANIFEST, ARRAYS = golden_outputs.load_archive()
INTENDED = golden_outputs.load_intended()
# The tests below need a class that did not change on purpose.
EXAMPLE = next(n for n in MANIFEST["talib"] if n not in INTENDED.issues)


@pytest.mark.parametrize("name", sorted(MANIFEST["classes"]))
def test_the_outputs_are_those_of_0_1_2(name):
    reason = judge(name, MANIFEST, ARRAYS, INTENDED)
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


def test_the_class_reference_names_every_int32_output():
    """And no other: docs/INDICATORS.md says that the rest is float64."""
    page = regenerate.PYTHON_API.parents[2] / "docs" / "INDICATORS.md"
    text = page.read_text(encoding="utf-8")
    table = text.partition("| Class | `int32` output |")[2].partition("\n\n")[0]
    named = set(re.findall(r"`([A-Z]\w+)`", table))
    integers = {
        name
        for name, case in MANIFEST["classes"].items()
        for key in case["outputs"]
        if ARRAYS[f"output/{name}/{key}"].dtype == np.int32
    }
    candles = {name for name in MANIFEST["classes"] if name.startswith("Candle")}
    assert candles <= integers
    assert named - candles == integers - candles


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
    assert set(INTENDED.issues) <= set(MANIFEST["classes"])
    for issue in INTENDED.issues.values():
        assert issue.startswith("https://github.com/kimnt93/taflow/issues/")


def pretend(monkeypatch, machine, c_library):
    monkeypatch.setattr("platform.machine", lambda: machine)
    monkeypatch.setattr("platform.libc_ver", lambda: (c_library, ""))


def test_only_another_architecture_gets_a_tolerance_for_all(monkeypatch):
    pretend(monkeypatch, "x86_64", "glibc")
    tolerated = {
        name
        for name in MANIFEST["classes"]
        if golden_outputs.tolerance_of(name)
    }
    assert tolerated == set(golden_outputs.LIBRARY_ROUNDING)
    assert tolerated.isdisjoint(MANIFEST["talib"])
    pretend(monkeypatch, "arm64", "")
    for name in MANIFEST["classes"]:
        assert golden_outputs.tolerance_of(name)


@pytest.mark.parametrize("c_library", ["", "musl"])
def test_another_c_library_forgives_the_named_classes_only(
    monkeypatch, c_library
):
    pretend(monkeypatch, "AMD64", c_library)
    named = golden_outputs.C_LIBRARY_CLASSES
    assert named < set(MANIFEST["classes"])
    for name in MANIFEST["classes"]:
        wide = golden_outputs.tolerance_of(name) == (1e-11, 1e-11)
        assert wide == (name in named)

    def with_change(name, factor):
        key = f"output/{name}/0"
        changed = ARRAYS | {key: ARRAYS[key] * factor}
        return judge(name, MANIFEST, changed, INTENDED)

    assert EXAMPLE not in named
    assert with_change(EXAMPLE, 1.0) is None
    assert "values differ" in with_change(EXAMPLE, 1 + 1e-14)
    for name in named:
        assert with_change(name, 1 + 1e-12) is None
        assert "values differ" in with_change(name, 1 + 1e-9)


def test_the_comparison_on_this_computer_is_stated():
    if not golden_outputs.same_architecture():
        warnings.warn(
            "the outputs of 0.1.2 come from x86-64; this computer compares "
            f"them with a tolerance: {golden_outputs.OTHER_ARCHITECTURE}",
            stacklevel=1,
        )
    elif not golden_outputs.same_c_library():
        warnings.warn(
            "the outputs of 0.1.2 come from glibc; this computer compares "
            f"{len(golden_outputs.C_LIBRARY_CLASSES)} classes with a "
            f"tolerance: {golden_outputs.OTHER_C_LIBRARY}",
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
    ("cpuinfo", "hint"),
    [
        ("flags\t\t: fpu sse4_2 avx", "without avx2 and fma"),
        ("flags\t\t: fpu sse4_2 avx avx2", "without fma"),
        ("flags\t\t: fpu avx avx2 fma", None),
        ("Features\t: fp asimd", None),
        (None, None),
    ],
    ids=["neither", "no fma", "both", "no flags line", "no file"],
)
def test_a_bit_difference_names_an_older_processor(
    monkeypatch, tmp_path, cpuinfo, hint
):
    path = tmp_path / "cpuinfo"
    if cpuinfo:
        path.write_text(f"processor\t: 0\n{cpuinfo}\n\nprocessor\t: 1\n")
    monkeypatch.setattr(golden_outputs, "CPUINFO", path)
    new = {"0": np.array([np.nan, 1.0, np.nextafter(2.0, 3.0), 0.0])}
    (difference,) = compare_outputs(OLD, new, None)
    assert "1 of 4 values differ, first at 2" in difference
    if hint:
        assert hint in difference
    else:
        assert "processor" not in difference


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


ISSUE = "https://github.com/kimnt93/taflow/issues/1"
CLOSE = np.arange(1.0, 9.0)
MADE_UP = (
    {
        "classes": {
            "Average": {
                "parameters": {},
                "inputs": ["close"],
                "returns": "ndarray",
                "outputs": ["0"],
            }
        },
        "talib": [],
    },
    {"input/close": CLOSE, "output/Average/0": CLOSE},
)


@pytest.fixture
def average(monkeypatch):
    """A class whose outputs in 0.1.2 are those of `factor = 1`."""

    class Average:
        factor = 1.0

        def extend(self, close):
            self.outputs = close * self.factor
            return self

        def compute(self):
            return self.outputs

    monkeypatch.setattr(taflow.indicators, "Average", Average, raising=False)
    return Average


def listed(issue, stored=None):
    """List the class for an issue, over what is stored so far."""
    _, *archive = stored or ({}, {"classes": {}}, {})
    return golden_outputs.Intended({"Average": issue}, *archive)


def refused(intended):
    """Return why the generator refuses the made-up class, or None."""
    try:
        regenerate.updated_archive(*MADE_UP, set(), intended)
    except regenerate.Refused as error:
        return str(error)
    return None


def test_a_change_must_be_listed_and_stored(average):
    unlisted = golden_outputs.Intended({}, {"classes": {}}, {})
    assert judge("Average", *MADE_UP, unlisted) is None
    average.factor = 1.5
    assert "8 of 8 values differ" in judge("Average", *MADE_UP, unlisted)
    assert "are not stored" in judge("Average", *MADE_UP, listed(ISSUE))
    stored = regenerate.updated_intended(*MADE_UP, listed(ISSUE))
    assert judge("Average", *MADE_UP, stored) is None
    assert refused(stored) is None


def test_a_listed_class_is_still_checked(average):
    average.factor = 1.5
    stored = regenerate.updated_intended(*MADE_UP, listed(ISSUE))
    average.factor = 1.6
    assert "changed again" in judge("Average", *MADE_UP, stored)
    again = regenerate.updated_intended(*MADE_UP, listed(ISSUE, stored))
    assert "changed again" in refused(again)
    # Another change on purpose has another issue.
    second = regenerate.updated_intended(*MADE_UP, listed(f"{ISSUE}2", stored))
    assert judge("Average", *MADE_UP, second) is None


def test_a_change_that_is_taken_back_leaves_the_list(average):
    average.factor = 1.5
    stored = regenerate.updated_intended(*MADE_UP, listed(ISSUE))
    average.factor = 1.0
    assert "no longer differ" in judge("Average", *MADE_UP, stored)
    assert "no longer differ" in refused(stored)
    emptied = regenerate.updated_intended(*MADE_UP, stored._replace(issues={}))
    assert emptied == ({}, {"classes": {}}, {})


def test_the_intended_outputs_are_those_of_the_list():
    assert set(INTENDED.manifest["classes"]) == set(INTENDED.issues)


def test_the_generator_refuses_a_changed_output():
    arrays = dict(ARRAYS)
    key = f"output/{EXAMPLE}/0"
    arrays[key] = arrays[key] + 1.0
    with pytest.raises(regenerate.Refused, match=EXAMPLE):
        regenerate.updated_archive(MANIFEST, arrays, set(), INTENDED)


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
    name = EXAMPLE
    manifest = {
        "classes": {k: v for k, v in MANIFEST["classes"].items() if k != name},
        "talib": [k for k in MANIFEST["talib"] if k != name],
    }
    arrays = {k: v for k, v in ARRAYS.items() if f"/{name}/" not in k}
    new_manifest, new_arrays = regenerate.updated_archive(
        manifest, arrays, set(MANIFEST["classes"]), INTENDED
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
        regenerate.updated_archive(
            {"classes": {}, "talib": []}, ARRAYS, {"NewAverage"}, INTENDED
        )
