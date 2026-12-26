"""What the packages carry: the licence, the links and a README that works alone."""

import re

import pytest
from release_checks import CRATES, ROOT, tomllib

PROJECT = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
README = (ROOT / "README.md").read_text(encoding="utf-8")
MAIN = "https://github.com/kimnt93/taflow/blob/main/"


@pytest.mark.parametrize("folder", ["taflow-core", "taflow-metrics"])
def test_a_crate_carries_the_licence_of_the_repository(folder):
    copy = ROOT / "crates" / folder / "LICENSE"
    assert copy.read_bytes() == (ROOT / "LICENSE").read_bytes()


def test_every_published_crate_has_a_licence_copy():
    published = set()
    for path in ROOT.glob("crates/*/Cargo.toml"):
        package = tomllib.loads(path.read_text(encoding="utf-8"))["package"]
        if package.get("publish", True):
            published.add(package["name"])
            assert path.with_name("LICENSE").is_file()
    assert published == set(CRATES)


def test_the_python_package_names_its_readme_licence_and_links():
    project = PROJECT["project"]
    assert project["readme"] == "README.md"
    assert project["license-files"] == ["LICENSE"]
    assert (ROOT / "python/taflow/py.typed").read_bytes() == b""
    for link in project["urls"].values():
        path = link.removeprefix(MAIN)
        assert path == link or (ROOT / path).is_file(), link


def test_the_readme_works_on_the_page_of_a_package():
    """PyPI and crates.io do not have the files beside it."""
    links = re.findall(r"\]\(([^)]+)\)", README)
    links += re.findall(r'(?:src|href)="([^"]+)"', README)
    assert len(links) > 30
    for link in links:
        assert link.startswith("https://"), link
        if link.startswith(MAIN):
            assert (ROOT / link.removeprefix(MAIN).split("#")[0]).is_file(), link
