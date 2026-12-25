"""The public Rust interface keeps everything that 0.1.2 has."""

import json
import os
import warnings

import pytest
import regenerate
import rust_interface

OLD = [
    "pub fn made_up::Average::append(&mut self, high: f64, low: f64) -> f64",
    "pub fn made_up::Average::new(period: usize) -> made_up::Average",
    "pub made_up::Average::period: usize",
    "pub struct made_up::Average",
    "impl core::marker::Send for made_up::Average",
]


def require_tools_or_skip():
    """Skip aloud without the tools; in CI their absence is a failure."""
    try:
        rust_interface.require_tools()
    except rust_interface.ToolMissing as error:
        if os.environ.get("CI"):
            raise
        message = f"the public Rust interface was NOT checked: {error}"
        warnings.warn(message, stacklevel=1)
        pytest.skip(message)


@pytest.mark.parametrize("package", rust_interface.PACKAGES)
def test_the_crate_keeps_the_public_interface(package):
    """CI runs this comparison in the job `Rust`, which has the tools."""
    require_tools_or_skip()
    breaks, additions = rust_interface.check_package(package)
    assert not breaks, "breaks users of 0.1.2:\n" + "\n".join(breaks)
    if additions:
        warnings.warn(
            "\n".join([rust_interface.advice(package, additions), *additions]),
            stacklevel=1,
        )


@pytest.mark.parametrize("package", rust_interface.PACKAGES)
def test_the_baseline_is_not_empty(package):
    items = rust_interface.load_items(package)
    assert any(item.startswith("pub struct ") for item in items)
    assert len(set(items)) == len(items)


@pytest.mark.parametrize(
    ("change", "expected"),
    [
        pytest.param(("Average", "Mean"), "is gone", id="name gone"),
        pytest.param(
            ("period: usize)", "length: usize)"),
            "is now pub fn made_up::Average::new(length: usize)",
            id="parameter renamed",
        ),
        pytest.param(
            ("high: f64, low: f64", "low: f64, high: f64"),
            "is now pub fn made_up::Average::append(&mut self, low: f64",
            id="parameter moved",
        ),
        pytest.param(
            ("low: f64", "low: f64, close: f64"),
            "low: f64, close: f64)",
            id="parameter added",
        ),
        pytest.param(("-> f64", "-> f32"), "-> f32", id="result changed"),
        pytest.param((OLD[0], ""), "append", id="method gone"),
        pytest.param(
            ("period: usize", "period: u32"), "is gone", id="field changed"
        ),
        pytest.param(("pub struct", "pub enum"), "is gone", id="kind changed"),
        pytest.param(("Send", "Sync"), "Send", id="trait gone"),
    ],
)
def test_a_break_is_named_and_cannot_be_regenerated(change, expected):
    new = [item.replace(*change) for item in OLD]
    assert expected in "\n".join(rust_interface.compare_items(OLD, new, {})[0])
    with pytest.raises(regenerate.Refused):
        regenerate.updated_items(OLD, new, {})


def test_private_fields_are_not_part_of_the_interface():
    send = "impl core::marker::Send for made_up::Average"
    generic = "impl<T> core::marker::Send for made_up::Of<T> where T: Send"
    items = [
        f"{send} where made_up::Private: core::marker::Send",
        send,
        "impl core::marker::Freeze for made_up::Average",
        generic,
    ]
    assert rust_interface.clean_items(items) == [send, generic]


def described(tmp_path, tree):
    """Return the paths of a made-up crate from a description like rustdoc's.

    In `tree` a dict is a module, a number declares an item, and a number in a
    list is a re-export of that item. A lowercase name with a number is a
    function, any other an enum. `"*": ["mode"]` is `pub use mode::*`; a name
    that is no module of the tree belongs to another crate.
    """
    index, modules, globs = {}, {}, []

    def add(number, name, inner):
        index[str(number)] = {"name": name, "inner": inner}
        return number

    def add_use(source, name, number):
        use = {"source": source, "name": name, "id": number}
        inner = {"use": {**use, "is_glob": number is None}}
        return add(100 + len(index), None, inner)

    def add_module(name, tree):
        items = []
        for key, value in tree.items():
            kind = "function" if key.islower() else "enum"
            declared = {kind: {"variants": []}}
            if key == "*":
                items += [add_use(source, source, None) for source in value]
                globs.extend(items[-len(value) :])
            elif isinstance(value, dict):
                items.append(add_module(key, value))
            elif isinstance(value, list):
                items.append(add_use(key, key, value[0]))
                index.setdefault(
                    str(value[0]), {"name": key, "inner": declared}
                )
            else:
                items.append(add(value, key, declared))
        modules[name] = add(
            100 + len(index), name, {"module": {"items": items}}
        )
        return modules[name]

    crate = {"root": add_module("made_up", tree), "index": index}
    for number in globs:
        use = index[str(number)]["inner"]["use"]
        use["id"] = modules.get(use["source"])
    rust_interface.follow_globs(crate)
    path = tmp_path / "made_up.json"
    path.write_text(json.dumps(crate))
    return rust_interface.public_paths(path)


# `Mode` is declared in `mode` and exported from the root as well.
TWO_PATHS = [
    "pub enum made_up::mode::Mode",
    "pub made_up::mode::Mode::Fast",
    "pub fn made_up::mode::Mode::code(self) -> i32",
    "pub enum made_up::Mode",
    "pub made_up::Mode::Fast",
    "impl core::clone::Clone for made_up::mode::Mode",
    "pub fn made_up::run(mode: made_up::mode::Mode)",
    "pub use made_up::Mode as made_up::mode::Mode",
]


def moved(items, new, *declared):
    """The tool now names the type by the path `new`, wherever it says it."""
    old = "made_up::mode::Mode"
    return [
        *(item for item in items if item.startswith(("pub enum", "pub use"))),
        *(
            item.replace(old, new)
            for item in items
            if not item.startswith(("pub enum", "pub use"))
        ),
        *declared,
    ]


def test_another_path_of_the_same_item_is_no_break(tmp_path):
    """A shorter re-export, and a definition that moved to a private module."""
    paths = described(tmp_path, {"Mode": [1], "mode": {"Mode": [1]}})
    new = moved(TWO_PATHS, "made_up::Mode")
    assert rust_interface.compare_items(TWO_PATHS, new, paths) == ([], [])
    assert regenerate.updated_items(TWO_PATHS, new, paths) == new


def test_a_new_path_of_an_old_item_is_an_addition(tmp_path):
    tree = {"Mode": [1], "a": {"Mode": 1}, "mode": {"Mode": [1]}}
    declared = "pub enum made_up::a::Mode"
    new = moved(TWO_PATHS, "made_up::a::Mode", declared)
    found = rust_interface.compare_items(
        TWO_PATHS, new, described(tmp_path, tree)
    )
    assert found == ([], [declared])


def test_an_old_path_that_is_gone_is_a_break(tmp_path):
    paths = described(tmp_path, {"Mode": 1})
    new = [
        item
        for item in moved(TWO_PATHS, "made_up::Mode")
        if "made_up::mode" not in item
    ]
    breaks, _ = rust_interface.compare_items(TWO_PATHS, new, paths)
    assert "pub enum made_up::mode::Mode\n    is gone" in breaks


@pytest.mark.parametrize(
    "tree",
    [{"Mode": 2, "mode": {"Mode": 1}}, {"Mode": 1, "mode": {"Mode": 2}}],
    ids=["shorter path", "longer path"],
)
def test_an_old_path_that_leads_to_another_type_is_a_break(tmp_path, tree):
    """Both types have the same name and members; only the items tell."""
    new = [item for item in TWO_PATHS if not item.startswith("pub use")]
    paths = described(tmp_path, tree)
    breaks, _ = rust_interface.compare_items(TWO_PATHS, new, paths)
    assert breaks == [f"{TWO_PATHS[-1]}\n    is gone"]


def test_a_type_of_the_same_name_does_not_stand_in(tmp_path):
    """`run` takes the other `Mode` now; both old paths still lead to one."""
    tree = {"Mode": [1], "mode": {"Mode": 1}, "other": {"Mode": 2}}
    new = [
        *TWO_PATHS[:-2],
        "pub fn made_up::run(mode: made_up::other::Mode)",
        TWO_PATHS[-1],
    ]
    paths = described(tmp_path, tree)
    (broken,) = rust_interface.compare_items(TWO_PATHS, new, paths)[0]
    assert broken.startswith("pub fn made_up::run")


@pytest.mark.parametrize(
    ("tree", "leads_to"),
    [
        pytest.param({"*": ["mode"]}, 1, id="module"),
        pytest.param({"*": ["a"], "a": {"*": ["mode"]}}, 1, id="two steps"),
        pytest.param({"*": ["a"], "a": {"Mode": [1]}}, 1, id="re-export"),
        pytest.param(
            {"*": ["a"], "a": {"*": ["b", "mode"]}, "b": {"*": ["a"]}},
            1,
            id="circle",
        ),
        pytest.param({"*": ["mode"], "Mode": 2}, 2, id="own name wins"),
        pytest.param({"*": ["mode"], "Mode": [2]}, 2, id="own import wins"),
        pytest.param(
            {"*": ["mode", "a"], "a": {"Mode": 2}}, None, id="ambiguous"
        ),
        pytest.param(
            {"*": ["b", "mode"], "a": {"Mode": 2}, "b": {"*": ["a", "mode"]}},
            None,
            id="ambiguous one step away",
        ),
        pytest.param(
            {"*": ["mode", "a"], "a": {"Mode": [1]}}, 1, id="same item twice"
        ),
        pytest.param({"*": ["elsewhere"]}, None, id="another crate"),
    ],
)
def test_a_glob_gives_what_rust_gives(tmp_path, tree, leads_to):
    """`leads_to` is the item behind `made_up::Mode`; `mode::Mode` is 1."""
    tree = {**tree, "mode": {"Mode": 1}, "first": {"Mode": [1]}}
    paths = described(tmp_path, {**tree, "second": {"Mode": [2]}})
    expected = {1: paths["made_up::first::Mode"], None: None}
    expected[2] = paths["made_up::second::Mode"]
    assert paths.get("made_up::Mode") == expected[leads_to]


def test_a_module_does_not_hide_the_function_of_a_glob():
    """`pub mod run; pub use run::*;` gives the module and the function."""
    use = {"source": "run", "name": "run", "id": 1, "is_glob": True}
    index = {
        "0": {"name": "made_up", "inner": {"module": {"items": [1, 2]}}},
        "1": {"name": "run", "inner": {"module": {"items": [3, 4]}}},
        "2": {"name": None, "inner": {"use": use}},
        "3": {"name": "run", "inner": {"function": {}}},
        "4": {"name": "Run", "inner": {"enum": {"variants": []}}},
    }
    rust_interface.follow_globs({"index": index})
    assert index["0"]["inner"]["module"]["items"] == [1, 3, 4]


def test_a_glob_of_an_enum_gives_its_variants():
    use = {"source": "Mode", "name": "Mode", "id": 1, "is_glob": True}
    index = {
        "0": {"name": "made_up", "inner": {"module": {"items": [1, 2, 4]}}},
        "1": {"name": "Mode", "inner": {"enum": {"variants": [3, 5]}}},
        "2": {"name": None, "inner": {"use": use}},
        "3": {"name": "Fast", "inner": {"variant": {}}},
        "4": {"name": "Slow", "inner": {"enum": {"variants": []}}},
        "5": {"name": "Slow", "inner": {"variant": {}}},
    }
    rust_interface.follow_globs({"index": index})
    assert index["0"]["inner"]["module"]["items"] == [1, 4, 3]


def test_a_glob_that_gives_the_old_paths_is_no_break(tmp_path):
    paths = described(tmp_path, {"*": ["mode"], "mode": {"Mode": 1}})
    new = moved(TWO_PATHS, "made_up::Mode")
    assert rust_interface.compare_items(TWO_PATHS, new, paths) == ([], [])


# Two types of one shape. `Down` has a second path in `gap`.
TWO_TYPES = [
    "pub struct made_up::Up",
    "pub fn made_up::Up::new() -> made_up::Up",
    "pub struct made_up::Down",
    "pub fn made_up::Down::new() -> made_up::Down",
    "pub struct made_up::gap::Down",
    "pub use made_up::Down as made_up::gap::Down",
]


def test_two_types_that_become_one_are_a_break(tmp_path):
    tree = {"Up": 1, "Down": [1], "gap": {"Down": [1]}}
    new = [
        *(item for item in TWO_TYPES if "Down::new" not in item),
        "pub use made_up::Down as made_up::Up",
    ]
    paths = described(tmp_path, tree)
    breaks, _ = rust_interface.compare_items(TWO_TYPES, new, paths)
    assert breaks == ["made_up::Down and made_up::Up\n    are now one type"]
    with pytest.raises(regenerate.Refused):
        regenerate.updated_items(TWO_TYPES, new, paths)


def test_two_names_of_one_alias_are_no_break(tmp_path):
    """Two aliases of the same type never were two types."""
    old = ["pub type made_up::Price = f64", "pub type made_up::Size = f64"]
    new = [*old, "pub use made_up::Price as made_up::Size"]
    paths = described(tmp_path, {"Price": 1, "Size": [1]})
    assert rust_interface.compare_items(old, new, paths) == ([], [])


def test_an_item_of_another_crate_is_an_addition():
    """The listing names it `pub use`, as this file does with a second path."""
    new = [*OLD, "pub use made_up::Float"]
    assert rust_interface.compare_items(OLD, new, {}) == ([], [new[-1]])
    assert rust_interface.compare_items(new, OLD, {})[0]


def test_an_addition_only_asks_to_regenerate():
    added = "pub fn made_up::Average::reset(&mut self)"
    new = [added, *OLD]
    assert rust_interface.compare_items(OLD, new, {}) == ([], [added])
    assert regenerate.updated_items(OLD, new, {}) == new
    assert "regenerate.py rust" in rust_interface.advice("taflow", [added])


def test_missing_tools_fail_in_ci_and_skip_elsewhere(monkeypatch):
    monkeypatch.setenv("PATH", "")
    monkeypatch.setenv("CI", "true")
    with pytest.raises(rust_interface.ToolMissing, match="cargo install"):
        require_tools_or_skip()
    monkeypatch.delenv("CI")
    skipped = pytest.raises(pytest.skip.Exception, match="NOT checked")
    with pytest.warns(UserWarning, match="NOT checked"), skipped:
        require_tools_or_skip()
