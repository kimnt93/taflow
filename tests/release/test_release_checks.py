"""The release stops for a wrong tag, manifest, changelog, approval or file."""

import http.server
import json
import shutil
import subprocess
import threading

import pytest
import release_checks as checks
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
    assert len(files) == 9
    assert checks.main(["compare", "--files", *files]) == 0
    crates = [name for name in files if name.endswith(".crate")]
    assert checks.main(["compare", "--only", ".crate", "--files", *crates]) == 0
    assert checks.main(["compare", "--files", *crates]) == 1
    assert ".whl is missing." in capsys.readouterr().out


@pytest.mark.parametrize("change", ["other bytes", "not tested", "extra", "missing"])
def test_a_file_that_was_not_tested_is_refused(built, capsys, change):
    name = sorted(checks.expected_files(VERSION))[0]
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


# --- crates.io ----------------------------------------------------------------


def test_a_crate_is_skipped_unless_it_waits_for_this_version():
    published = {"taflow": None, "taflow-metrics": {"0.1.0", "0.2.0"}, "c": {"0.1.0"}}
    upload, (first, second) = checks.crates_to_publish("0.2.0", published)
    assert upload == ["c"]
    assert first.startswith("::warning::taflow is not on crates.io yet.")
    assert "by hand: see docs/RELEASING.md" in first
    assert second == "::notice::taflow-metrics 0.2.0 is on crates.io already."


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
