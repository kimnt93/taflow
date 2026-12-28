"""The release stops for a wrong tag, manifest, changelog, approval or file."""

import hashlib
import http.server
import io
import json
import re
import shutil
import subprocess
import threading
import urllib.error

import pytest
import release_checks as checks
from packaging.requirements import Requirement
from release_checks import ROOT, Refused

VERSION = checks.versions()["pyproject.toml"]
PLACES = [
    "pyproject.toml",
    "Cargo.toml",
    "Cargo.lock",
    "uv.lock",
    "CHANGELOG.md",
    "python/taflow/__init__.py",
    *(path.relative_to(ROOT) for path in ROOT.glob("crates/*/Cargo.toml")),
]
CHANGELOG = """# Changelog

## [Unreleased]

## [1.2.0] - 2026-01-31

### Added
- One, see [the guide](docs/RUST.md#limits) and [#1](https://github.com/a/b/pull/1).

## [1.1.0] - 2025-12-31

- Old.
"""


@pytest.fixture
def repository(tmp_path):
    """A copy of every file that names the version, with nothing unreleased."""
    for place in PLACES:
        (tmp_path / place).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(ROOT / place, tmp_path / place)
    changelog = (tmp_path / "CHANGELOG.md").read_text(encoding="utf-8")
    head, _, rest = changelog.partition("## [Unreleased]\n")
    released = rest[rest.index("## [") :]
    text = f"{head}## [Unreleased]\n\n{released}"
    (tmp_path / "CHANGELOG.md").write_text(text, encoding="utf-8")
    return tmp_path


def edit(repository, place, old, new):
    path = repository / place
    text = path.read_text(encoding="utf-8")
    assert old in text
    path.write_text(text.replace(old, new, 1), encoding="utf-8")


def test_every_place_of_this_repository_names_one_version():
    assert checks.check_versions() == VERSION
    assert len(checks.versions()) == 8


def test_the_right_tag_passes(repository):
    assert checks.check_versions(repository, f"v{VERSION}") == VERSION


@pytest.mark.parametrize("tag", [VERSION, f"v{VERSION}.1", "v9.9.9", "v", ""])
def test_a_wrong_tag_is_refused(repository, tag):
    with pytest.raises(Refused, match=f"the version needs v{VERSION}"):
        checks.check_versions(repository, tag)


@pytest.mark.parametrize(
    ("place", "old", "new", "named"),
    [
        ("Cargo.toml", f'version = "{VERSION}"', 'version = "9.9.9"', "Cargo.toml"),
        (
            "crates/taflow-core/Cargo.toml",
            "version.workspace = true",
            'version = "9.9.9"',
            "crates/taflow-core/Cargo.toml",
        ),
        *(
            (
                "Cargo.lock",
                f'name = "{package}"\nversion = "{VERSION}"',
                f'name = "{package}"\nversion = "9.9.9"',
                f"{package} in Cargo.lock",
            )
            for package in checks.WORKSPACE
        ),
        (
            "uv.lock",
            f'name = "taflow"\nversion = "{VERSION}"',
            'name = "taflow"\nversion = "9.9.9"',
            "taflow in uv.lock",
        ),
        (
            "python/taflow/__init__.py",
            f'__version__ = "{VERSION}"',
            '__version__ = "9.9.9"',
            "python/taflow/__init__.py",
        ),
        ("CHANGELOG.md", f"## [{VERSION}]", "## [9.9.9]", "CHANGELOG.md"),
    ],
)
def test_a_place_that_differs_is_refused_by_name(repository, place, old, new, named):
    edit(repository, place, old, new)
    with pytest.raises(Refused) as refusal:
        checks.check_versions(repository, f"v{VERSION}")
    assert str(refusal.value) == f"{named} says 9.9.9, pyproject.toml says {VERSION}."


def test_a_bump_of_pyproject_alone_names_every_other_place(repository):
    old, new = f'version = "{VERSION}"', 'version = "9.9.9"'
    edit(repository, "pyproject.toml", old, new)
    with pytest.raises(Refused) as refusal:
        checks.check_versions(repository)
    assert len(str(refusal.value).splitlines()) == 7


@pytest.mark.parametrize(
    ("text", "why"),
    [
        ("# Changelog\n\n## [Unreleased]\n\n- New.\n", "no section of a released"),
        (CHANGELOG.replace("## [Unreleased]\n\n", ""), "begin with a section"),
        (CHANGELOG.replace(" - 2026-01-31", ""), "has no date"),
        (CHANGELOG.replace("2026-01-31", "soon"), "has no date"),
        ("## [Unreleased]\n\n## [1.2.0] - 2026-01-31\n\n", "is empty"),
    ],
    ids=["no section", "no Unreleased", "no date", "wrong date", "empty"],
)
def test_a_changelog_without_the_section_is_refused(text, why):
    with pytest.raises(Refused, match=why):
        checks.released_section(text)


def test_a_tag_is_refused_while_the_changelog_has_unreleased_entries(repository):
    edit(repository, "CHANGELOG.md", "[Unreleased]\n", "[Unreleased]\n\n- New.\n")
    assert checks.check_versions(repository) == VERSION
    with pytest.raises(Refused, match=r"entries under \[Unreleased\]"):
        checks.check_versions(repository, f"v{VERSION}")


def test_the_release_text_is_the_section_with_whole_links():
    notes = checks.release_notes(CHANGELOG, "1.2.0", "a/b")
    assert notes == (
        "### Added\n- One, see [the guide]"
        "(https://github.com/a/b/blob/v1.2.0/docs/RUST.md#limits) "
        "and [#1](https://github.com/a/b/pull/1).\n"
    )
    with pytest.raises(Refused, match="not \\[1.1.0\\]"):
        checks.release_notes(CHANGELOG, "1.1.0", "a/b")


def test_the_release_text_of_this_repository_fits_on_github():
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    notes = checks.release_notes(changelog, VERSION, "kimnt93/taflow")
    assert 0 < len(notes) < 125_000


# --- The approval -------------------------------------------------------------

REVIEWER = {"type": "User", "reviewer": {"login": "owner"}}


def rules(*reviewers):
    rule = {"type": "required_reviewers", "reviewers": list(reviewers)}
    return {"protection_rules": [{"type": "branch_policy"}, rule]}


@pytest.mark.parametrize(
    ("status", "body", "why"),
    [
        (404, {}, "does not exist"),
        (403, {}, "did not show"),
        (500, {}, "did not show"),
        (200, {}, "no required reviewer"),
        (200, {"protection_rules": []}, "no required reviewer"),
        (200, {"protection_rules": [{"type": "wait_timer"}]}, "no required reviewer"),
        (200, rules(), "no required reviewer"),
        (200, rules(REVIEWER), None),
    ],
)
def test_only_a_required_reviewer_is_an_approval(
    monkeypatch, capsys, status, body, why
):
    """The command asks a server that answers as GitHub does."""
    asked = []

    class GitHub(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            asked.append((self.path, self.headers["Authorization"]))
            self.send_response(status)
            self.end_headers()
            self.wfile.write(json.dumps(body).encode())

        def log_message(self, *_):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 0), GitHub)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    monkeypatch.setenv("GITHUB_API_URL", f"http://127.0.0.1:{server.server_port}")
    monkeypatch.setenv("GITHUB_REPOSITORY", "a/b")
    monkeypatch.setenv("GITHUB_TOKEN", "secret")
    try:
        code = checks.main(["environment"])
        reported = checks.main(["environment", "--report"])
    finally:
        server.shutdown()
        server.server_close()
    text = capsys.readouterr().out
    assert asked == [("/repos/a/b/environments/release", "Bearer secret")] * 2
    assert "secret" not in text
    assert reported == 0
    assert code == (1 if why else 0)
    if why:
        assert f"::error::{'The' if status in (200, 404) else 'GitHub'}" in text
        assert why in text
        assert "::notice::A release would stop here." in text


def test_an_approval_that_an_administrator_can_skip_is_said(monkeypatch, capsys):
    answer = (200, {**rules(REVIEWER), "can_admins_bypass": True})
    monkeypatch.setattr(checks, "read_environment", lambda *_: answer)
    monkeypatch.setenv("GITHUB_REPOSITORY", "a/b")
    monkeypatch.setenv("GITHUB_TOKEN", "secret")
    assert checks.main(["environment"]) == 0
    assert "::warning::An administrator can skip" in capsys.readouterr().out


# --- The files ----------------------------------------------------------------


@pytest.fixture
def built(tmp_path, monkeypatch):
    """Every file of a release and the records of its tests."""
    monkeypatch.setenv("GITHUB_OUTPUT", str(tmp_path / "output"))
    for name in checks.expected_files(VERSION):
        path = tmp_path / "dist" / name
        path.parent.mkdir(exist_ok=True)
        path.write_text(name)
        record = tmp_path / "tested" / f"{name}.txt"
        assert checks.main(["record", "--to", str(record), str(path)]) == 0
    return tmp_path


def collect(folder):
    records = ["--records", str(folder / "tested")]
    return checks.main(["collect", "--files", str(folder / "dist"), *records])


def test_the_tested_files_pass_until_the_upload(built, monkeypatch, capsys):
    assert collect(built) == 0
    output = (built / "output").read_text()
    sums = output.split("<<END_OF_VALUE\n")[1].split("\nEND_OF_VALUE")[0]
    monkeypatch.setenv("SUMS", sums)
    files = [str(path) for path in checks.files_below(built / "dist")]
    assert len(files) == 11
    assert checks.main(["compare", "--files", *files]) == 0
    crates = [name for name in files if name.endswith(".crate")]
    assert checks.main(["compare", "--only", ".crate", "--files", *crates]) == 0
    assert checks.main(["compare", "--files", *crates]) == 1
    assert ".whl is missing." in capsys.readouterr().out


@pytest.mark.parametrize(
    "name", [min(checks.expected_files(VERSION)), *checks.REQUIREMENT_FILES]
)
@pytest.mark.parametrize("change", ["other bytes", "not tested", "extra", "missing"])
def test_a_file_that_was_not_tested_is_refused(built, capsys, change, name):
    path = built / "dist" / name
    record = built / "tested" / f"{name}.txt"
    if change == "other bytes":
        path.write_text("other")
        why = f"{name} is not the file that was tested"
    elif change == "not tested":
        record.unlink()
        why = f"{name} was not tested."
    elif change == "extra":
        (built / "dist" / "extra.whl").write_text("extra")
        why = "extra.whl was not tested."
    else:
        path.unlink()
        record.unlink()
        why = f"{name} is missing."
    assert collect(built) == 1
    assert f"::error::{why}" in capsys.readouterr().out
    assert not (built / "output").exists()


# --- The files that pip and uv read ---------------------------------------------

RELEASE = "https://github.com/a/b/releases/download/v9.8.7/"
BUILD = "git+https://github.com/a/b@v9.8.7"
SYSTEMS = [
    ("linux", "x86_64", "taflow-9.8.7-cp310-abi3-manylinux_2_28_x86_64.whl"),
    ("linux", "aarch64", "taflow-9.8.7-cp310-abi3-manylinux_2_28_aarch64.whl"),
    ("darwin", "arm64", "taflow-9.8.7-cp310-abi3-macosx_11_0_arm64.whl"),
    ("darwin", "x86_64", "taflow-9.8.7-cp310-abi3-macosx_10_12_x86_64.whl"),
    ("win32", "AMD64", "taflow-9.8.7-cp310-abi3-win_amd64.whl"),
    ("win32", "x86_64", "taflow-9.8.7-cp310-abi3-win_amd64.whl"),
    ("win32", "ARM64", None),
    ("win32", "x86", None),
    ("linux", "riscv64", None),
    ("linux", "i686", None),
    ("linux", "armv7l", None),
    ("freebsd14", "amd64", None),
    ("freebsd14", "x86_64", None),
    ("linux", "arm64", None),
    ("darwin", "ppc64", None),
]


def requirements(name, version="9.8.7"):
    text = checks.requirement_files(version, "a/b")[name]
    assert text.endswith("\n")
    return [Requirement(line) for line in text.splitlines()]


def test_every_wheel_of_the_release_is_in_one_line_of_the_two_files():
    """And no other wheel: the names of the release come from the same list."""
    assert set(checks.requirement_files("9.8.7", "a/b")) == set(
        checks.REQUIREMENT_FILES
    )
    assert list(checks.WHEEL_SYSTEMS) == list(checks.WHEEL_PLATFORMS)
    found = [line for name in checks.REQUIREMENT_FILES for line in requirements(name)]
    assert {line.name for line in found} == {"taflow"}
    addresses = [line.url for line in found]
    wheels = {name for name in checks.expected_files("9.8.7") if name.endswith(".whl")}
    assert len(wheels) == 6
    assert sorted(addresses) == sorted([BUILD, *(RELEASE + name for name in wheels)])


@pytest.mark.parametrize(("system", "machine", "wheel"), SYSTEMS)
def test_each_system_finds_one_line(system, machine, wheel):
    """Without a line, pip would install nothing and report no error."""
    names = {"sys_platform": system, "platform_machine": machine}
    lines = requirements("taflow.txt")
    found = [line.url for line in lines if line.marker.evaluate(names)]
    assert found == [RELEASE + wheel if wheel else BUILD]


def test_the_systems_of_this_table_are_those_of_the_wheels():
    named = {wheel for _, _, wheel in SYSTEMS if wheel}
    (musl,) = requirements("taflow-musl.txt")
    assert musl.marker is None
    assert named | {musl.url.removeprefix(RELEASE)} == {
        name for name in checks.expected_files("9.8.7") if name.endswith(".whl")
    }


def test_a_new_wheel_without_its_system_is_refused(monkeypatch):
    monkeypatch.setitem(checks.WHEEL_PLATFORMS, "windows-arm64", "win_arm64")
    with pytest.raises(KeyError, match="windows-arm64"):
        checks.requirement_files("9.8.7", "a/b")


def test_the_command_writes_the_files_of_this_version(tmp_path, monkeypatch):
    monkeypatch.setenv("GITHUB_REPOSITORY", "kimnt93/taflow")
    assert checks.main(["requirements", "--to", str(tmp_path)]) == 0
    texts = checks.requirement_files(VERSION, "kimnt93/taflow")
    assert {path.name: path.read_text() for path in tmp_path.iterdir()} == texts
    for text in texts.values():
        addresses = re.findall(r"https://\S+", text)
        assert len(addresses) == len(text.splitlines())
        for address in addresses:
            assert address.startswith("https://github.com/kimnt93/taflow")
            assert set(re.findall(r"\d+\.\d+\.\d+", address)) == {VERSION}


# --- The tag of a version that is out -----------------------------------------


@pytest.fixture
def clone(repository):
    """A checkout of main with a tag there, and one on another branch."""

    def git(*arguments):
        name = ["-c", "user.name=a", "-c", "user.email=a@example.com"]
        command = ["git", *name, "-c", "core.autocrlf=false", *arguments]
        done = subprocess.run(command, cwd=repository, capture_output=True, text=True)
        assert done.returncode == 0, done.stderr
        return done.stdout.strip()

    git("init", "--quiet", "--initial-branch=main")
    git("add", ".")
    git("commit", "--quiet", "-m", "one")
    git("tag", "-a", f"v{VERSION}", "-m", "with a text")
    git("switch", "--quiet", "-c", "other")
    git("commit", "--quiet", "--allow-empty", "-m", "beside main")
    git("tag", "v7.0.0")
    git("switch", "--quiet", "main")
    git("commit", "--quiet", "--allow-empty", "-m", "months later")
    return repository, git


def test_the_tag_of_an_old_commit_of_main_is_found(clone):
    folder, git = clone
    commit = checks.commit_of_tag(f"v{VERSION}", folder)
    assert commit == git("rev-parse", "HEAD~1")


@pytest.mark.parametrize(
    ("tag", "why"),
    [
        ("v7.0.0", "is not on main"),
        ("v8.0.0", "does not exist"),
        ("main", "is no tag"),
        ("v1.2", "is no tag"),
        ("v1.2.3-rc1", "is no tag"),
        (f"{VERSION}", "is no tag"),
        (f"v{VERSION}\n", "is no tag"),
        (f"v{VERSION} v7.0.0", "is no tag"),
        (f"refs/tags/v{VERSION}", "is no tag"),
        ("--help", "is no tag"),
        ("v1.2.3;id", "is no tag"),
        ("v1.2.3$(id)", "is no tag"),
        ("v１.2.3", "is no tag"),
        ("", "is no tag"),
    ],
)
def test_another_text_than_a_tag_on_main_is_refused(clone, tag, why):
    with pytest.raises(Refused, match=why):
        checks.commit_of_tag(tag, clone[0])


def test_a_text_that_is_no_tag_reaches_no_command(monkeypatch):
    monkeypatch.setattr(checks, "_run", lambda *_, **__: pytest.fail("it ran"))
    with pytest.raises(Refused):
        checks.commit_of_tag("v1.2.3;id")


@pytest.mark.parametrize(
    ("ref", "code"),
    [
        ("refs/heads/main", 0),
        ("refs/heads/main2", 1),
        ("refs/heads/other", 1),
        (f"refs/tags/v{VERSION}", 1),
        ("refs/tags/main", 1),
        ("refs/pull/1/merge", 1),
    ],
)
def test_only_main_may_publish(monkeypatch, tmp_path, capsys, ref, code):
    monkeypatch.setenv("GITHUB_REF", ref)
    monkeypatch.setenv("GITHUB_OUTPUT", str(tmp_path / "output"))
    monkeypatch.setattr(checks, "commit_of_tag", lambda _: "0" * 40)
    assert checks.main(["tag", "--tag", f"v{VERSION}"]) == code
    assert (tmp_path / "output").exists() is (code == 0)
    assert ("on the branch main, not" in capsys.readouterr().out) is (code == 1)


def test_the_versions_of_another_checkout_are_compared(repository, capsys):
    edit(repository, "Cargo.toml", f'version = "{VERSION}"', 'version = "9.9.9"')
    command = ["versions", "--tag", f"v{VERSION}", "--source", str(repository)]
    assert checks.main(command) == 1
    assert "::error::Cargo.toml says 9.9.9" in capsys.readouterr().out


# --- crates.io ----------------------------------------------------------------

SUMS = {"taflow-0.2.0.crate": "a" * 64, "taflow-metrics-0.2.0.crate": "b" * 64}


@pytest.mark.parametrize(
    ("there", "upload"),
    [
        ([{"0.1.0": "0"}, {"0.1.0": "0"}], ["taflow", "taflow-metrics"]),
        ([{"0.1.0": "0", "0.2.0": "a" * 64}, {"0.1.0": "0"}], ["taflow-metrics"]),
        ([{"0.2.0": "a" * 64}, {"0.2.0": "b" * 64}], []),
        # An old version after a newer one.
        ([{"0.3.0": "0"}, {"0.3.0": "0"}], ["taflow", "taflow-metrics"]),
    ],
)
def test_only_the_missing_crates_are_uploaded(there, upload):
    published = dict(zip(checks.CRATES, there))
    assert checks.crates_to_publish("0.2.0", SUMS, published) == upload


def test_a_crate_that_the_registry_does_not_know_is_refused():
    published = {"taflow": {"0.2.0": "a" * 64}, "taflow-metrics": None}
    with pytest.raises(Refused) as refusal:
        checks.crates_to_publish("0.2.0", SUMS, published)
    assert str(refusal.value) == (
        "taflow-metrics is not on crates.io yet. Its first upload is made by "
        "hand: see docs/RELEASING.md."
    )


def test_another_crate_under_the_same_version_is_refused():
    published = {"taflow": {"0.2.0": "c" * 64}, "taflow-metrics": {}}
    with pytest.raises(Refused, match="another taflow-0.2.0.crate than the release"):
        checks.crates_to_publish("0.2.0", SUMS, published)


@pytest.fixture
def ask(monkeypatch, tmp_path):
    """Run the command `registry` and return its exit code and its outputs."""
    monkeypatch.setenv("GITHUB_OUTPUT", str(tmp_path / "output"))
    sums = {name: "a" * 64 for name in checks.expected_files(VERSION)}
    monkeypatch.setenv("SUMS", checks.write_sums(sums))

    def run(registry, there):
        monkeypatch.setattr(checks, "crate_versions", there)
        code = checks.main(["registry", "--registry", registry])
        path = tmp_path / "output"
        return code, path.read_text() if path.exists() else ""

    return run


def test_the_registry_crates_io_is_asked_before_the_approval(ask, capsys):
    code, output = ask("crates.io", lambda crate: {})
    assert code == 0
    assert "upload<<END_OF_VALUE\ntaflow taflow-metrics\n" in output
    assert re.search(r"^rust<<END_OF_VALUE\n\d+\.\d+\.\d+\nEND_OF_VALUE$", output, re.M)
    code, output = ask("crates.io", lambda crate: None)
    assert code == 1
    assert "hand: see docs/RELEASING.md" in capsys.readouterr().out


def test_nothing_to_upload_is_no_error(ask, capsys):
    code, output = ask("crates.io", lambda crate: {VERSION: "a" * 64})
    assert code == 0
    assert "upload<<END_OF_VALUE\n\nEND_OF_VALUE\n" in output
    assert "has " + VERSION + " of every crate already" in capsys.readouterr().out


def test_pypi_is_not_asked_and_the_owner_is_told_so(ask, capsys):
    code, output = ask("PyPI", lambda crate: pytest.fail("it asked crates.io"))
    assert (code, output) == (0, "")
    text = capsys.readouterr().out
    assert "::notice::Nobody can ask PyPI" in text
    assert "docs/RELEASING.md" in text


def test_the_index_of_crates_io_is_read(monkeypatch):
    lines = [{"vers": "0.1.0", "cksum": "a"}, {"vers": "0.2.0", "cksum": "b"}]
    asked = []

    def urlopen(url, timeout):
        asked.append(url)
        if url.endswith("/taflow-metrics"):
            raise urllib.error.HTTPError(url, 404, "not found", {}, None)
        return io.BytesIO("\n".join(map(json.dumps, lines)).encode())

    monkeypatch.setattr(checks.urllib.request, "urlopen", urlopen)
    assert checks.crate_versions("taflow") == {"0.1.0": "a", "0.2.0": "b"}
    assert checks.crate_versions("taflow-metrics") is None
    assert asked[0] == "https://index.crates.io/ta/fl/taflow"


def test_an_old_tag_is_packed_with_its_own_rust(tmp_path):
    path = tmp_path / ".github/workflows/release.yml"
    path.parent.mkdir(parents=True)
    text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
    now = checks.rust_of(ROOT)
    path.write_text(text.replace(now, "1.99.0"), encoding="utf-8")
    assert checks.rust_of(tmp_path) == "1.99.0"
    for wrong in ("stable", "1.98.1 $(id)", ""):
        path.write_text(text.replace(now, wrong), encoding="utf-8")
        with pytest.raises(Refused, match="no single version of Rust"):
            checks.rust_of(tmp_path)


# --- The GitHub release -------------------------------------------------------


class GitHubReleases:
    """The parts of `gh release` that the workflow uses, for one tag."""

    def __init__(self):
        self.release = None
        self.published = False
        self.breaks_at = None

    def __call__(self, _, action, tag, *rest):
        try:
            text = getattr(self, action)(*rest)
        except RuntimeError as error:
            return subprocess.CompletedProcess([], 1, "", f"{error}\n")
        return subprocess.CompletedProcess([], 0, text or "", "")

    def view(self, *_):
        if self.release is None:
            raise RuntimeError("release not found")
        assets = list(self.release.values())
        return json.dumps({"isDraft": not self.published, "assets": assets})

    def create(self, *options):
        assert self.release is None
        assert {"--draft", "--verify-tag"} <= set(options)
        self.release = {}

    def upload(self, *paths):
        assert paths[-1] == "--clobber"
        for count, path in enumerate(paths[:-1]):
            name, digest = next(iter(checks.checksums([checks.Path(path)]).items()))
            whole = count != self.breaks_at
            state = "uploaded" if whole else "starter"
            asset = {"name": name, "state": state, "digest": f"sha256:{digest}"}
            self.release[name] = asset
            if not whole:
                raise RuntimeError("the connection broke")

    def edit(self, *options):
        assert options == ("--draft=false",)
        self.published = True


@pytest.fixture
def github(monkeypatch):
    releases = GitHubReleases()
    monkeypatch.setattr(checks, "gh", releases)
    return releases


@pytest.fixture
def files(tmp_path):
    paths = [tmp_path / name for name in ("a.whl", "b.whl", "c.crate")]
    for path in paths:
        path.write_text(path.name)
    return paths


def publish(files):
    return checks.publish_release("v1.2.0", files[0].with_name("notes.md"), files)


def test_a_release_is_published_with_every_file(github, files):
    assert publish(files) == ["a.whl", "b.whl", "c.crate"]
    assert github.published
    assert set(github.release) == {"a.whl", "b.whl", "c.crate"}


def test_a_second_run_finishes_a_broken_release(github, files):
    github.breaks_at = 1
    with pytest.raises(Refused, match="the connection broke"):
        publish(files)
    assert not github.published
    github.breaks_at = None
    assert publish(files) == ["b.whl", "c.crate"]
    assert github.published


def test_a_second_run_changes_no_published_file(github, files):
    publish(files)
    files[0].write_text("another build")
    before = dict(github.release)
    assert publish(files) == []
    assert github.release == before


def test_a_draft_takes_the_file_of_the_new_build(github, files):
    publish(files)
    github.published = False
    files[0].write_text("another build")
    assert publish(files) == ["a.whl"]


def test_another_answer_than_not_found_makes_no_release(github, files, monkeypatch):
    def view(*_):
        raise RuntimeError("HTTP 502")

    monkeypatch.setattr(github, "view", view)
    with pytest.raises(Refused, match="HTTP 502"):
        publish(files)
    assert github.release is None


# --- The files of a release that is out ---------------------------------------


class PublishedRelease:
    """What `gh` answers about one release, with small files."""

    def __init__(self):
        self.contents = {n: n.encode() for n in checks.expected_files(VERSION)}
        self.release = {
            "tag_name": f"v{VERSION}",
            "draft": False,
            "assets": [
                {
                    "name": name,
                    "state": "uploaded",
                    "digest": f"sha256:{hashlib.sha256(data).hexdigest()}",
                    "uploader": {"login": "github-actions[bot]"},
                }
                for name, data in self.contents.items()
            ],
        }
        self.error = ""

    def __call__(self, *arguments):
        if self.error:
            return subprocess.CompletedProcess([], 1, "", self.error)
        if arguments[0] == "api":
            assert arguments == ("api", f"repos/a/b/releases/tags/v{VERSION}")
            return subprocess.CompletedProcess([], 0, json.dumps(self.release), "")
        *command, folder = arguments
        tag = f"v{VERSION}"
        assert command == ["release", "download", tag, "--repo", "a/b", "--dir"]
        checks.Path(folder).mkdir()
        for name, data in self.contents.items():
            (checks.Path(folder) / name).write_bytes(data)
        return subprocess.CompletedProcess([], 0, "", "")


@pytest.fixture
def published(monkeypatch, tmp_path):
    release = PublishedRelease()
    monkeypatch.setattr(checks, "gh", release)
    monkeypatch.setenv("GITHUB_REPOSITORY", "a/b")
    monkeypatch.setenv("GITHUB_OUTPUT", str(tmp_path / "output"))
    return release


def download(folder):
    command = ["download", "--tag", f"v{VERSION}", "--to", str(folder / "dist")]
    return checks.main(command)


def test_the_files_of_the_release_reach_the_upload(
    published, tmp_path, monkeypatch, capsys
):
    assert download(tmp_path) == 0
    text = capsys.readouterr().out
    for name, data in published.contents.items():
        assert f"{hashlib.sha256(data).hexdigest()}  {name}\n" in text
    output = (tmp_path / "output").read_text()
    sums = output.split("<<END_OF_VALUE\n")[1].split("\nEND_OF_VALUE")[0]
    monkeypatch.setenv("SUMS", sums)
    files = [str(path) for path in checks.files_below(tmp_path / "dist")]
    assert checks.main(["compare", "--files", *files]) == 0
    checks.Path(files[0]).write_text("changed after the approval")
    assert checks.main(["compare", "--files", *files]) == 1


FIRST = min(checks.expected_files(VERSION))


def change(release, **values):
    (asset,) = (a for a in release.release["assets"] if a["name"] == FIRST)
    asset.update(values)


@pytest.mark.parametrize(
    ("fault", "why"),
    [
        (lambda r: r.release.update(draft=True), "no published GitHub release"),
        (lambda r: r.release.update(tag_name="v0.1.0"), "no published GitHub release"),
        (lambda r: r.release["assets"].pop(), "is missing in the release"),
        (lambda r: r.release.update(assets=[]), "is missing in the release"),
        (lambda r: change(r, name="extra.whl"), "extra.whl does not belong"),
        (
            lambda r: change(r, uploader={"login": "somebody"}),
            f"{FIRST} was uploaded by somebody, not by github-actions",
        ),
        (lambda r: change(r, uploader=None), "was uploaded by None"),
        (lambda r: change(r, state="starter"), f"upload of {FIRST} did not end"),
        (lambda r: change(r, digest=None), f"no SHA-256 for {FIRST}"),
        (lambda r: change(r, digest="md5:" + "0" * 32), "no SHA-256"),
        (
            lambda r: change(r, digest="sha256:" + "0" * 64),
            f"differs from what GitHub shows: {FIRST}.",
        ),
        (
            lambda r: r.contents.update({FIRST: b"other"}),
            f"differs from what GitHub shows: {FIRST}.",
        ),
        (lambda r: r.contents.pop(FIRST), f"differs from what GitHub shows: {FIRST}."),
        (
            lambda r: r.contents.update(more=b""),
            "differs from what GitHub shows: more.",
        ),
        (
            lambda r: setattr(r, "error", "gh: Not Found (HTTP 404)"),
            "no published GitHub release",
        ),
        (lambda r: setattr(r, "error", "HTTP 502"), "gh failed: HTTP 502"),
    ],
)
def test_a_release_that_is_not_the_one_of_the_workflow_is_refused(
    published, tmp_path, capsys, fault, why
):
    fault(published)
    assert download(tmp_path) == 1
    text = capsys.readouterr().out
    assert "::error::" in text
    assert why in text
    assert not (tmp_path / "output").exists()
