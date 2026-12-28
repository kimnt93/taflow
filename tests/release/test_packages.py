"""What the packages carry, and what the documents say about installing them."""

import re

import pytest
from release_checks import (
    CRATES,
    REQUIREMENT_FILES,
    ROOT,
    WHEEL_PLATFORMS,
    tomllib,
    versions,
)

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
    assert len(links) > 20
    for link in links:
        assert link.startswith("https://"), link
        if link.startswith(MAIN):
            assert (ROOT / link.removeprefix(MAIN).split("#")[0]).is_file(), link


def test_the_readme_leads_to_every_document():
    guides = {f"docs/{path.name}" for path in (ROOT / "docs").glob("*.md")}
    others = {"INSTALL.md", "CONTRIBUTING.md", "AGENTS.md", "CHANGELOG.md", "LICENSE"}
    for path in guides | others | {"verify/CORRECTNESS.md"}:
        assert f"]({MAIN}{path})" in README, path
    assert "](https://github.com/kimnt93/taflow/tree/main/skills/taflow)" in README


VERSION = versions()["pyproject.toml"]
SKILLS = sorted((ROOT / "skills").rglob("*.md"))
OWN_SKILLS = sorted((ROOT / ".agents/skills").rglob("*.md"))
PAGES = {
    path.relative_to(ROOT).as_posix(): path.read_text(encoding="utf-8")
    for path in (
        ROOT / "README.md",
        ROOT / "INSTALL.md",
        ROOT / "CONTRIBUTING.md",
        ROOT / "AGENTS.md",
        *(ROOT / "docs").glob("*.md"),
        *SKILLS,
        *OWN_SKILLS,
    )
}
INSTALL = "INSTALL.md"
REPOSITORY = "https://github.com/kimnt93/taflow"
# GitHub leads from this address to the file of the newest release.
NEWEST = f"{REPOSITORY}/releases/latest/download/taflow.txt"


def section(page, heading):
    """Return the text from a heading to the next one of the same or a higher level."""
    level = heading.index(" ")
    text = PAGES[page].partition(f"\n{heading}\n")[2]
    assert text, f"{page} has no {heading}"
    # A line with one # is a comment of a shell example.
    return re.split(rf"\n#{{2,{level}}} ", text)[0]


def steps(first, last):
    """Return the text of the install page between two steps, such as **2. and **3."""
    text = PAGES[INSTALL].partition(f"\n**{first} ")[2]
    text, found, _rest = text.partition(f"\n**{last} ")
    assert text and found, (first, last)
    return text


def blocks(text):
    return re.findall(r"^```bash\n(.*?)\n```$", text, re.M | re.S)


def test_the_install_page_has_every_way_for_uv_and_for_pip():
    install = section(INSTALL, "## Python")
    uv = "uv pip install --python .venv --upgrade "
    pip = ".venv/bin/python -m pip install --upgrade "
    assert blocks(steps("2.", "3.")) == [f"{uv}-r {NEWEST}", f"{pip}-r {NEWEST}"]
    assert blocks(steps("3.", "4."))[1:] == [
        f'{uv}"git+{REPOSITORY}"',
        f'{pip}"git+{REPOSITORY}"',
    ]
    assert "This gives the newest `main`." in steps("3.", "4.")
    assert "For the newest release, write `@TAG` behind" in steps("3.", "4.")
    # The checkout stays a way to install.
    assert f"git clone {REPOSITORY}\n" in install
    assert "\nmake install\n" in install
    adapters = section(INSTALL, "### With Polars and Arrow")
    extra = PROJECT["project"]["optional-dependencies"]["adapters"]
    commands = blocks(adapters)
    assert len(commands) == 2
    for command in commands:
        assert sorted(re.findall(r'"([^"]+)"', command)) == sorted(extra)


def test_the_install_page_names_the_system_of_every_wheel():
    """The names of the wheels are those of the release; the sentence follows them."""
    text = " ".join(steps("2.", "3.").split())
    named = {
        "Linux with glibc 2.28 or newer on x86-64 and ARM64": {
            "manylinux_2_28_x86_64",
            "manylinux_2_28_aarch64",
        },
        "Linux with musl 1.2 or newer on x86-64": {"musllinux_1_2_x86_64"},
        "macOS 11 or newer on Apple silicon": {"macosx_11_0_arm64"},
        "10.12 or newer on Intel": {"macosx_10_12_x86_64"},
        "Windows on x86-64": {"win_amd64"},
    }
    assert set.union(*named.values()) == set(WHEEL_PLATFORMS.values())
    for system in named:
        assert system in text, system
    assert "write `taflow-musl.txt` in place of `taflow.txt`" in text


def test_the_one_line_for_python_stands_in_two_places():
    """Every other page leads to the install page."""
    holders = {
        page for page, text in PAGES.items() if "releases/latest/download" in text
    }
    assert holders == {"README.md", INSTALL}
    assert blocks(section("README.md", "## Install"))[0] == (
        f"uv pip install --upgrade -r {NEWEST}"
    )
    assert f"]({MAIN}{INSTALL})" in section("README.md", "## Install")
    assert "](../INSTALL.md)" in section("docs/PYTHON.md", "## Install")
    assert "](../INSTALL.md#rust)" in section("docs/RUST.md", "## Add the crates")
    assert "](../INSTALL.md#with-polars-and-arrow)" in PAGES["docs/DATA.md"]


def test_a_command_names_only_files_that_each_release_has():
    for page, text in PAGES.items():
        assert not re.search(r"\.whl\b.*https?:|https?:\S*\.whl", text), page
        for name in re.findall(r"releases/latest/download/([\w.-]+)", text):
            assert name in REQUIREMENT_FILES, page


def test_the_crates_come_from_the_newest_release():
    name_of_tag = f"{REPOSITORY}/releases/latest"
    add = f"cargo add --git {REPOSITORY} --tag"
    crates = " ".join(CRATES)
    first, second = blocks(section("README.md", "## Install"))[1].splitlines()
    assert name_of_tag in first and first.startswith("TAG=$(curl ")
    assert second == f'{add} "$TAG" {crates}'
    _tools, tag, add_crates, _run = blocks(section(INSTALL, "## Rust"))
    assert tag.startswith("curl ") and tag.endswith(f" {name_of_tag}")
    assert add_crates == f"{add} TAG {crates}"


def anchors(path):
    """Return the names that a link to a heading of a page can have."""
    text = re.sub(
        r"^ *```.*?^ *```", "", path.read_text(encoding="utf-8"), flags=re.M | re.S
    )
    headings = re.findall(r"^#+ (.+)$", text, re.M)
    return {
        re.sub(r"[^\w\- ]", "", heading.lower()).replace(" ", "-")
        for heading in headings
    }


@pytest.mark.parametrize("page", sorted(PAGES))
def test_a_link_leads_to_a_file_and_a_heading_of_the_repository(page):
    text = re.sub(r"^ *```.*?^ *```", "", PAGES[page], flags=re.M | re.S)
    for link in re.findall(r"\]\(([^)\s]+)\)", text):
        inside = re.match(rf"{REPOSITORY}/(?:blob|tree)/main/(.*)", link)
        if inside:
            target, folder = inside[1], ROOT
        elif "://" in link:
            continue
        else:
            target, folder = link, (ROOT / page).parent
        name, _, anchor = target.partition("#")
        path = (folder / name).resolve() if name else ROOT / page
        assert path.is_relative_to(ROOT) and path.exists(), link
        assert not anchor or anchor in anchors(path), link


NUMBER = r"v?\d+\.\d+(?:\.\d+)?"
# A way to name one release of taflow in a command, an address or a manifest.
PINS = [
    rf"kimnt93/taflow(?:\.git)?@{NUMBER}",
    rf"kimnt93/taflow/(?:blob|tree|raw|archive|releases/(?:tag|download))/{NUMBER}",
    rf"(?:--branch|--tag|checkout|rev|tag)[ =\"]+{NUMBER}",
    rf"\btaflow(?:-metrics)?(?:\[\w+\])?[ ]?(?:[=~<>!]=?|[-@_]){NUMBER}",
]


def named_versions(page, text, version=VERSION):
    """Return each place where a text for users names a version that will grow old.

    That is a pin of taflow to any version, and the version of the package itself.
    Two texts may name the latter, because they stay true: what is so "since" a
    version, and the benchmark of README.md, which says what was measured.
    """
    if page == "README.md":
        head, found, rest = text.partition("\n## Benchmark\n")
        text = head + found + "\n## " + rest.partition("\n## ")[2]
    found = [match for pin in PINS for match in re.findall(pin, text)]
    text = re.sub(rf"\bsince v?{re.escape(version)}(?![\w.]*\d)", "", text)
    return found + re.findall(rf"(?<![\d.]){re.escape(version)}(?!\.?\d)", text)


@pytest.mark.parametrize("page", sorted(PAGES))
def test_a_new_release_needs_no_change_of_a_page(page):
    assert named_versions(page, PAGES[page]) == []


@pytest.mark.parametrize(
    "text",
    [
        "This page is for version 9.8.7.",
        "taflow 9.8.7 has 393 classes",
        "It prints `v9.8.7`",
        "https://github.com/kimnt93/taflow/blob/v9.8.7/docs/PYTHON.md",
        "https://github.com/kimnt93/taflow/blob/v0.1.2/docs/PYTHON.md",
        "https://github.com/kimnt93/taflow/releases/download/v1.0.0/taflow.txt",
        'pip install "git+https://github.com/kimnt93/taflow@v0.1.2"',
        'taflow = { git = "https://github.com/kimnt93/taflow", tag = "v0.1.2" }',
        "git clone --branch v0.1.2 https://github.com/kimnt93/taflow",
        "cargo add --git https://github.com/kimnt93/taflow --tag v0.1.2 taflow",
        "pip install taflow==0.1.2",
        "taflow-0.1.2-cp310-abi3-win_amd64.whl",
        "deprecated since 9.8.7, and version 9.8.7 is the newest",
    ],
)
def test_the_rule_finds_a_version_in_a_text_for_users(text):
    assert named_versions("INSTALL.md", text, "9.8.7")


def test_the_rule_leaves_what_stays_true():
    for text in (
        "These items are deprecated since 9.8.7 too.",
        "The default of 0.1.2 stays until 1.0.",
        "pandas-ta-classic 0.6.52, numpy 19.8.7 and 9.8.71",
        "Rust 1.87 or newer, `polars>=0.20`",
    ):
        assert not named_versions("docs/RUST.md", text, "9.8.7"), text
    measured = "# T\n{}\n## Benchmark\n\ntaflow 9.8.7\n\n## Documents\n"
    assert not named_versions("README.md", measured.format(""), "9.8.7")
    assert named_versions("README.md", measured.format("9.8.7"), "9.8.7")
    assert named_versions("INSTALL.md", measured.format(""), "9.8.7")


INSTRUCTIONS = "## Instructions for a coding agent"


def test_the_install_page_uses_no_other_source_and_no_other_rights():
    text = PAGES[INSTALL]
    given = re.search(r"```text\n(.*?)```", section(INSTALL, INSTRUCTIONS), re.S)[1]
    assert set(re.findall(r"https?://\S+", given)) == {
        f"{REPOSITORY}/blob/main/INSTALL.md",
        REPOSITORY,
    }
    commands = "\n".join(blocks(text))
    assert "sudo" not in commands
    assert "--break-system-packages" not in commands
    assert not re.search(r"\|\s*(?:ba|z)?sh\b", commands)
    assert "wget" not in commands
    # curl only asks where the newest release is, and throws the page away.
    curls = [line for line in commands.splitlines() if "curl" in line]
    assert len(curls) == 1 and " -sSo /dev/null " in curls[0]
    for address in re.findall(r"https?://[^\s\"')>]+", commands):
        assert address.startswith(REPOSITORY), address


def test_the_pages_speak_of_instructions():
    for page in ("README.md", INSTALL, "skills/taflow/SKILL.md"):
        assert "prompt" not in PAGES[page].lower(), page


def registry_lookups(text):
    """Return the install commands that would ask a registry for this package."""
    text = text.replace("\\\n", " ")
    installs = r"^.*\b(?:pip3? install|uv add|cargo (?:add|install))\b.*"
    return [
        command
        for command in re.findall(installs, text, re.M)
        if re.search(r"taflow", re.sub(r"\S*(?://|\./|dist/)\S*", "", command))
        and not re.search(r"@ (?:git\+)?https://github\.com/kimnt93/taflow", command)
        and not re.search(
            r"\bcargo add --git https://github\.com/kimnt93/taflow(?= )", command
        )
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
        "cargo add --git https://github.com/kimnt93/taflow-other taflow",
        "cargo add --tag v1 taflow",
        "pip install --upgrade taflow",
        "pip install --find-links https://github.com/kimnt93/taflow/releases taflow",
    ):
        assert registry_lookups(lookup), lookup
    for right in (
        f"pip install --upgrade -r {NEWEST}",
        f"cargo add --git {REPOSITORY} --tag TAG taflow taflow-metrics",
        "pip install ./taflow-0.2.0-cp310-abi3-win_amd64.whl",
        'pip install "taflow[adapters] @ git+https://github.com/kimnt93/taflow"',
        "pip install pandas",
    ):
        assert not registry_lookups(right), right
