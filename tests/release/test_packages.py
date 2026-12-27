"""What the packages carry: the licence, the links and a README that works alone."""

import re

import pytest
from release_checks import CRATES, ROOT, expected_files, tomllib, versions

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


VERSION = versions()["pyproject.toml"]
DOWNLOAD = "https://github.com/kimnt93/taflow/releases/download/"
PAGES = {
    path.relative_to(ROOT).as_posix(): path.read_text(encoding="utf-8")
    for path in (ROOT / "README.md", *(ROOT / "docs").glob("*.md"))
}


def wheel_links(text):
    return set(re.findall(rf"{re.escape(DOWNLOAD)}[^\s\"')>]+", text))


@pytest.mark.parametrize("page", ["README.md", "docs/PYTHON.md"])
def test_the_install_section_names_every_wheel_of_this_version(page):
    install = PAGES[page].partition("\n## Install\n")[2].partition("\n## ")[0]
    wheels = {name for name in expected_files(VERSION) if name.endswith(".whl")}
    assert len(wheels) == 6
    assert wheel_links(install) == {f"{DOWNLOAD}v{VERSION}/{name}" for name in wheels}
    for link in wheel_links(install):
        assert f'pip install "{link}"\n' in install
    # The checkout and the repository stay ways to install.
    assert 'pip install "git+https://github.com/kimnt93/taflow"' in install
    assert "make install" in install
    assert "taflow[adapters] @ " + DOWNLOAD in install
    assert f"from version {VERSION}" in " ".join(install.split()).lower()


@pytest.mark.parametrize("page", sorted(PAGES))
def test_a_page_names_no_file_that_a_release_does_not_have(page):
    # RELEASING.md leaves the place of the version open.
    text = PAGES[page].replace("<version>", VERSION)
    assert text == PAGES[page] or page == "docs/RELEASING.md"
    links = {f"{DOWNLOAD}v{VERSION}/{name}" for name in expected_files(VERSION)}
    assert wheel_links(text) <= links


def registry_lookups(text):
    """Return the install commands that would ask a registry for this package."""
    text = text.replace("\\\n", " ")
    installs = r"^.*\b(?:pip3? install|uv add|cargo (?:add|install))\b.*"
    return [
        command
        for command in re.findall(installs, text, re.M)
        if re.search(r"taflow", re.sub(r"\S*(?://|\./|dist/)\S*", "", command))
        and not re.search(r"@ (?:git\+)?https://github\.com/kimnt93/taflow", command)
    ]


def test_an_install_command_names_an_address_or_a_file():
    for page, text in PAGES.items():
        if page == "docs/RELEASING.md":
            text, _, after = text.partition("### Set up PyPI")
            # Only here, for the time after the upload.
            assert len(registry_lookups(after)) == 1
        assert not registry_lookups(text), page
    for lookup in (
        "pip install taflow",
        'uv pip install "taflow==0.2.0"',
        'pip install -U "taflow[adapters]"',
        "uv pip install --python a \\\n  taflow",
        "cargo add taflow",
    ):
        assert registry_lookups(lookup), lookup
    for right in (
        f'pip install "{DOWNLOAD}v0.2.0/taflow-0.2.0-cp310-abi3-win_amd64.whl"',
        "pip install ./taflow-0.2.0-cp310-abi3-win_amd64.whl",
        'pip install "taflow[adapters] @ git+https://github.com/kimnt93/taflow"',
        "pip install pandas",
    ):
        assert not registry_lookups(right), right
