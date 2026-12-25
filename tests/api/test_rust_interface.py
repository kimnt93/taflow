"""The public Rust interface keeps everything that 0.1.2 has."""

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
    assert expected in "\n".join(rust_interface.compare_items(OLD, new)[0])
    with pytest.raises(regenerate.Refused):
        regenerate.updated_items(OLD, new)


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


def test_an_addition_only_asks_to_regenerate():
    added = "pub fn made_up::Average::reset(&mut self)"
    new = [added, *OLD]
    assert rust_interface.compare_items(OLD, new) == ([], [added])
    assert regenerate.updated_items(OLD, new) == new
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
