"""A pytest plugin: leave out the tests that a file names, and no other.

    PYTHONPATH=tests/release python -m pytest -p left_out --left-out <file>

`--deselect` takes the start of a name and says nothing about one that does not
exist. Here a line is a whole name, and a line without its test stops the run:
a test with a new name cannot drop out unseen.
"""

from pathlib import Path

import pytest


def pytest_addoption(parser):
    parser.addoption("--left-out", type=Path, help="one test name on each line")


def read_names(path):
    """Return the lines of the file without the comments."""
    lines = path.read_text(encoding="utf-8").splitlines()
    return [line for line in lines if line and not line.startswith("#")]


@pytest.hookimpl(tryfirst=True)
def pytest_collection_modifyitems(config, items):
    path = config.getoption("--left-out")
    if path is None:
        return
    names = read_names(path)
    found = {item.nodeid for item in items}
    if missing := [name for name in names if name not in found]:
        raise pytest.UsageError(f"{path} names no test: {missing}")
    config.hook.pytest_deselected(
        items=[item for item in items if item.nodeid in names]
    )
    items[:] = [item for item in items if item.nodeid not in names]
