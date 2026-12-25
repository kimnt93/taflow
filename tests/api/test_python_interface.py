"""The public Python interface keeps everything that 0.1.2 has."""

import enum
import os
import subprocess
import sys
import types
import warnings
from pathlib import Path

import pytest
import python_interface
import regenerate


def test_the_build_keeps_the_public_interface(capsys):
    baseline = python_interface.load_interface(regenerate.PYTHON_API)
    breaks, additions = python_interface.compare_interfaces(
        baseline, python_interface.dump_interface()
    )
    assert not breaks, "breaks callers of 0.1.2:\n" + "\n".join(breaks)
    if additions:
        message = (
            f"{len(additions)} additions to the public interface; add them "
            "with: uv run python tests/api/regenerate.py python golden"
        )
        warnings.warn("\n".join([message, *additions]), stacklevel=1)
        if os.environ.get("GITHUB_ACTIONS"):
            with capsys.disabled():
                print(f"\n::warning::{message}")


def test_the_committed_file_is_what_the_generator_writes():
    text = regenerate.PYTHON_API.read_text(encoding="utf-8")
    interface = python_interface.interface_from_text(text)
    assert python_interface.interface_to_text(interface) == text


def interface_of(source, **names):
    """Describe a made-up module, given as source or as ready objects."""
    module = types.ModuleType("taflow_made_up")
    exec(source, vars(module))
    vars(module).update(names)
    return {"taflow_made_up": python_interface.describe_names(module)}


OLD = """
class Average:
    def __init__(self, period=10, kind="simple", *, strict=False): ...
    def append(self, high, low): ...
    @property
    def value(self): ...
"""


@pytest.mark.parametrize(
    ("change", "expected"),
    [
        pytest.param(
            ("class Average", "class Mean"),
            ["taflow_made_up.Average is gone"],
            id="name gone",
        ),
        pytest.param(
            ("period=10", "length=10"),
            ["taflow_made_up.Average: parameter 'period' is gone"],
            id="parameter renamed",
        ),
        pytest.param(
            ('period=10, kind="simple"', 'kind="simple", period=10'),
            [
                "taflow_made_up.Average: parameter 'period' moved "
                "from place 1 to 2",
                "taflow_made_up.Average: parameter 'kind' moved "
                "from place 2 to 1",
            ],
            id="parameter moved",
        ),
        pytest.param(
            ("high, low", "low, high"),
            [
                "taflow_made_up.Average.append: parameter 'high' moved "
                "from place 1 to 2",
                "taflow_made_up.Average.append: parameter 'low' moved "
                "from place 2 to 1",
            ],
            id="inputs swapped",
        ),
        pytest.param(
            ("period=10", "period=11"),
            [
                "taflow_made_up.Average: parameter 'period' had the default "
                "10, has 11"
            ],
            id="default changed",
        ),
        pytest.param(
            ("strict=False", "strict=0"),
            [
                "taflow_made_up.Average: parameter 'strict' had the default "
                "False, has 0"
            ],
            id="default of another type",
        ),
        pytest.param(
            ("strict=False", "strict"),
            [
                "taflow_made_up.Average: parameter 'strict' lost its default "
                "False"
            ],
            id="default gone",
        ),
        pytest.param(
            ("high, low", "high, low, close"),
            [
                "taflow_made_up.Average.append: new parameter 'close' "
                "has no default"
            ],
            id="parameter without default added",
        ),
        pytest.param(
            ("period=10", "period=10, offset=0"),
            [
                "taflow_made_up.Average: parameter 'kind' moved "
                "from place 2 to 3"
            ],
            id="optional parameter added in the middle",
        ),
        pytest.param(
            ('kind="simple", *,', '*, kind="simple",'),
            [
                "taflow_made_up.Average: parameter 'kind' was positional "
                "or keyword, is keyword-only"
            ],
            id="parameter became keyword-only",
        ),
        pytest.param(
            ("def append", "def add"),
            ["taflow_made_up.Average.append is gone"],
            id="method gone",
        ),
        pytest.param(
            ("    @property\n", ""),
            ["taflow_made_up.Average.value: kind was property, is method"],
            id="kind of a member changed",
        ),
        pytest.param(
            (OLD, "def Average(period=10): ..."),
            ["taflow_made_up.Average: kind was class, is function"],
            id="kind of a name changed",
        ),
    ],
)
def test_a_break_is_named_and_cannot_be_regenerated(change, expected):
    old = interface_of(OLD)
    new = interface_of(OLD.replace(*change))
    assert old != new
    assert python_interface.compare_interfaces(old, new)[0] == expected
    with pytest.raises(regenerate.Refused, match="taflow_made_up"):
        regenerate.updated_interface(old, new)


@pytest.mark.parametrize(
    ("change", "expected"),
    [
        pytest.param(
            ("*, strict=False", "offset=0, *, strict=False"),
            ["taflow_made_up.Average: new parameter 'offset'"],
            id="optional parameter added at the end",
        ),
        pytest.param(
            ("high, low", "high, low=0"),
            [
                "taflow_made_up.Average.append: parameter 'low' has the new "
                "default 0"
            ],
            id="parameter became optional",
        ),
        pytest.param(
            ("    @property", "    def reset(self): ...\n    @property"),
            ["taflow_made_up.Average.reset"],
            id="method added",
        ),
        pytest.param(
            ("class Average", "class Mean: ...\nclass Average"),
            ["taflow_made_up.Mean"],
            id="name added",
        ),
    ],
)
def test_an_addition_only_asks_to_regenerate(change, expected):
    old = interface_of(OLD)
    new = interface_of(OLD.replace(*change))
    assert python_interface.compare_interfaces(old, new) == ([], expected)
    assert regenerate.updated_interface(old, new) == new


class Mode(enum.IntEnum):
    SIMPLE = 0
    WEIGHTED = 1


NAN = float("nan")


@pytest.mark.parametrize(
    ("old", "new", "same"),
    [
        (NAN, float("nan"), True),
        (NAN, 0.0, False),
        (0.0, -0.0, False),
        (1, 1.0, False),
        ("None", None, False),
        (Mode.SIMPLE, Mode.SIMPLE, True),
        (Mode.SIMPLE, Mode.WEIGHTED, False),
        (Mode.SIMPLE, 0, False),
        # A sentinel and a function show their memory address in `repr`.
        (object(), object(), True),
        (object(), NAN, False),
        (lambda: None, lambda: None, True),
        ((NAN, [object()]), (NAN, [object()]), True),
        ((1, 2), (2, 1), False),
    ],
)
def test_defaults_that_are_hard_to_compare(old, new, same):
    def described(default):
        def function(x=default): ...

        return interface_of("", function=function)

    breaks, _ = python_interface.compare_interfaces(
        described(old), described(new)
    )
    assert (breaks == []) is same


def test_the_values_of_an_enum_are_guarded():
    source = "import enum\nclass Mode(enum.IntEnum):\n    SIMPLE = 0"
    breaks, _ = python_interface.compare_interfaces(
        interface_of(source), interface_of(source.replace("= 0", "= 1"))
    )
    assert breaks == ["taflow_made_up.Mode.SIMPLE: value was 0, is 1"]


def test_a_repeated_name_is_written_once_and_read_back():
    entry = interface_of(OLD)["taflow_made_up"]["Average"]
    other = {"kind": "function", "parameters": []}
    interface = {
        "first": {"Average": entry, "Other": entry},
        "second": {"Average": entry, "Other": other},
    }
    text = python_interface.interface_to_text(interface)
    assert text.count('"same_as": "first"') == 1
    assert python_interface.interface_from_text(text) == interface


def test_a_missing_baseline_is_not_made_again(tmp_path):
    with pytest.raises(regenerate.Refused, match="get it back from git"):
        regenerate.may_read(tmp_path / "python_api.json", create=False)


def test_the_generator_refuses_and_writes_nothing(tmp_path):
    """Run the real command against a baseline that promises one name more."""
    copy = tmp_path / "tests" / "api"
    copy.mkdir(parents=True)
    for path in Path(__file__).parent.glob("*.py"):
        (copy / path.name).write_bytes(path.read_bytes())
    interface = python_interface.load_interface(regenerate.PYTHON_API)
    interface["taflow"]["GoneAverage"] = {"kind": "class", "parameters": []}
    baseline = copy / "python_api.json"
    baseline.write_text(python_interface.interface_to_text(interface))
    before = baseline.read_bytes()
    done = subprocess.run(
        [sys.executable, str(copy / "regenerate.py"), "python"],
        text=True,
        capture_output=True,
    )
    assert done.returncode == 1
    assert "taflow.GoneAverage is gone" in done.stderr
    assert baseline.read_bytes() == before


@pytest.mark.parametrize(
    ("change", "expected"),
    [
        pytest.param(
            ("enum.IntEnum", "enum.Enum"),
            ["taflow_made_up.Mode: type was IntEnum, is Enum"],
            id="base of an enum changed",
        ),
        pytest.param(
            ('"Mode", "run"', '"Mode"'),
            ["taflow_made_up.run is no longer in __all__"],
            id="export gone",
        ),
    ],
)
def test_the_kind_of_an_enum_and_the_exports_are_guarded(change, expected):
    source = (
        "import enum\n"
        '__all__ = ["Mode", "run"]\n'
        "class Mode(enum.IntEnum):\n    SIMPLE = 0\n"
        "def run(): ...\n"
        "def helper(): ..."
    )
    old, new = interface_of(source), interface_of(source.replace(*change))
    assert python_interface.compare_interfaces(old, new) == (expected, [])
    more = interface_of(source.replace('"run"]', '"run", "helper"]'))
    assert python_interface.compare_interfaces(old, more) == (
        [],
        ["taflow_made_up.helper is now in __all__"],
    )


def made_up_submodule(source):
    module = types.ModuleType("taflow.made_up_submodule")
    exec(source, vars(module))
    return {"taflow": {"made_up": python_interface.describe(module)}}


@pytest.mark.parametrize("exports", ["", "__all__ = ['flags', 'LIMIT']\n"])
def test_the_names_of_a_public_submodule_are_guarded(exports):
    """Without `__all__` an imported name is not one of the module."""
    source = f"{exports}from json import dumps\nLIMIT = 3\ndef flags(ids): ..."
    old = made_up_submodule(source)
    names = {"flags", "LIMIT"} if exports else {"flags"}
    assert set(old["taflow"]["made_up"]["members"]) == names
    gone = made_up_submodule(source.replace("flags", "marks"))
    breaks, _ = python_interface.compare_interfaces(old, gone)
    assert breaks == ["taflow.made_up.flags is gone"]
    renamed = made_up_submodule(source.replace("ids", "sessions"))
    breaks, _ = python_interface.compare_interfaces(old, renamed)
    assert "taflow.made_up.flags: parameter 'ids' is gone" in breaks


def test_the_baseline_holds_the_names_of_the_submodules():
    interface = python_interface.load_interface(regenerate.PYTHON_API)
    for module, name in (
        ("session", "session_flags"),
        ("rolling_apply", "rolling_apply"),
        ("execution", "Pipeline"),
        ("ma_type", "MaType"),
    ):
        assert name in interface["taflow"][module]["members"]
    for module in ("indicators", "metrics"):
        names = interface[f"taflow.{module}"].values()
        assert all(e["members"] for e in names if e["kind"] == "module")
