#!/usr/bin/env python3
"""The decisions of `release.yml` and `publish.yml`, one command for each step.

`test_release_checks.py` tests this file. It needs only the standard library, and
some commands need `git` or `gh`. A refusal is one plain sentence for each
reason, and exit code 1.

    python3 tests/release/release_checks.py versions
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # Python 3.10, where pytest brings tomli
    import tomli as tomllib

ROOT = Path(__file__).resolve().parents[2]
ENVIRONMENT = "release"
MAIN = "refs/heads/main"
# GitHub keeps this name for the token of a workflow run: no account can have it.
UPLOADER = "github-actions[bot]"
REGISTRIES = ("PyPI", "crates.io")
CRATES = ("taflow", "taflow-metrics")
WORKSPACE = (*CRATES, "taflow-python")
# The wheels of one release, by the name of their target in the workflow.
WHEEL_PLATFORMS = {
    "linux-x86_64": "manylinux_2_28_x86_64",
    "linux-aarch64": "manylinux_2_28_aarch64",
    "musl-x86_64": "musllinux_1_2_x86_64",
    "macos-arm64": "macosx_11_0_arm64",
    "macos-x86_64": "macosx_10_12_x86_64",
    "windows-x86_64": "win_amd64",
}
# How pip and uv know the system of a wheel. They do not tell musl from glibc, so the
# wheel for musl has a file of its own.
WHEEL_SYSTEMS = {
    "linux-x86_64": ("linux", ("x86_64",)),
    "linux-aarch64": ("linux", ("aarch64",)),
    "musl-x86_64": None,
    "macos-arm64": ("darwin", ("arm64",)),
    "macos-x86_64": ("darwin", ("x86_64",)),
    # Python says the first, and uv can say the second for another computer.
    "windows-x86_64": ("win32", ("AMD64", "x86_64")),
}
REQUIREMENT_FILES = ("taflow.txt", "taflow-musl.txt")
SECTION = re.compile(r"^## \[(?P<name>[^\]]+)\](?: - (?P<date>.*))?$", re.M)
RELATIVE_LINK = re.compile(r"\]\((?![a-z]+:|#)([^)]+)\)")


class Refused(Exception):
    """The release must not go on; the text says why."""


def _run(*command: str, cwd: Path | None = None) -> subprocess.CompletedProcess[str]:
    return subprocess.run(command, capture_output=True, text=True, check=False, cwd=cwd)


# --- Versions and changelog ---------------------------------------------------


def changelog_sections(text: str) -> list[tuple[str, str | None, str]]:
    """Return the name, the date and the text of each section, newest first."""
    heads = list(SECTION.finditer(text))
    ends = [head.start() for head in heads[1:]] + [len(text)]
    return [
        (head["name"], head["date"], text[head.end() : end].strip())
        for head, end in zip(heads, ends)
    ]


def released_section(text: str) -> tuple[str, str]:
    """Return the version and the text of the newest released section."""
    sections = changelog_sections(text)
    if not sections or sections[0][0] != "Unreleased":
        raise Refused("CHANGELOG.md does not begin with a section [Unreleased].")
    if len(sections) == 1:
        raise Refused("CHANGELOG.md has no section of a released version.")
    version, date, body = sections[1]
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", date or ""):
        raise Refused(f"The section [{version}] of CHANGELOG.md has no date.")
    if not body:
        raise Refused(f"The section [{version}] of CHANGELOG.md is empty.")
    return version, body


def _toml(root: Path, name: str) -> dict:
    return tomllib.loads((root / name).read_text(encoding="utf-8"))


def _locked(root: Path, name: str, package: str) -> str:
    packages = _toml(root, name)["package"]
    found = [p["version"] for p in packages if p["name"] == package]
    return ", ".join(found) or "missing"


def versions(root: Path = ROOT) -> dict[str, str]:
    """Return the version that each place of the repository names."""
    found = {
        "pyproject.toml": _toml(root, "pyproject.toml")["project"]["version"],
        "Cargo.toml": _toml(root, "Cargo.toml")["workspace"]["package"]["version"],
    }
    for manifest in sorted(root.glob("crates/*/Cargo.toml")):
        version = _toml(manifest.parent, "Cargo.toml")["package"]["version"]
        if version != {"workspace": True}:
            found[manifest.relative_to(root).as_posix()] = str(version)
    for package in WORKSPACE:
        found[f"{package} in Cargo.lock"] = _locked(root, "Cargo.lock", package)
    found["taflow in uv.lock"] = _locked(root, "uv.lock", "taflow")
    source = (root / "python/taflow/__init__.py").read_text(encoding="utf-8")
    named = re.search(r'^__version__ = "([^"]*)"$', source, re.M)
    found["python/taflow/__init__.py"] = named[1] if named else "missing"
    changelog = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    found["CHANGELOG.md"] = released_section(changelog)[0]
    return found


def check_versions(root: Path = ROOT, tag: str | None = None) -> str:
    """Return the version of the repository, or refuse with each difference.

    With a tag, the tag must name it too, and nothing may be unreleased.
    """
    found = versions(root)
    expected = found["pyproject.toml"]
    problems = [
        f"{place} says {version}, pyproject.toml says {expected}."
        for place, version in found.items()
        if version != expected
    ]
    if tag is not None:
        if tag != f"v{expected}":
            problems.append(f"The tag is {tag}, the version needs v{expected}.")
        changelog = (root / "CHANGELOG.md").read_text(encoding="utf-8")
        if changelog_sections(changelog)[0][2]:
            problems.append("CHANGELOG.md has entries under [Unreleased].")
    if problems:
        raise Refused("\n".join(problems))
    return expected


def release_notes(changelog: str, version: str, repository: str) -> str:
    """Return the section of a version, with links that work on another page."""
    newest, body = released_section(changelog)
    if newest != version:
        raise Refused(f"The newest section of CHANGELOG.md is [{newest}], not [{version}].")
    base = f"https://github.com/{repository}/blob/v{version}/"
    return RELATIVE_LINK.sub(lambda link: f"]({base}{link[1]})", body) + "\n"


# --- The tag of a version that is out -----------------------------------------


def check_ref(ref: str) -> None:
    """Refuse a run that was not started on the branch main."""
    if ref != MAIN:
        raise Refused(f"Start this workflow on the branch main, not on {ref!r}.")


def commit_of_tag(tag: str, root: Path = ROOT) -> str:
    """Return the commit of a tag `v<version>` that is on main.

    The tag is a text that somebody typed: nothing uses it before its form is
    right. The checkout is that of main, with every tag and commit.
    """
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise Refused(f"{tag!r} is no tag of a release, such as v0.2.0.")
    name = f"refs/tags/{tag}^{{commit}}"
    found = _run("git", "rev-parse", "--verify", "--quiet", name, cwd=root)
    if found.returncode:
        raise Refused(f"The tag {tag} does not exist.")
    commit = found.stdout.strip()
    on_main = _run("git", "merge-base", "--is-ancestor", commit, "HEAD", cwd=root)
    if on_main.returncode:
        raise Refused(f"The commit {commit} of the tag {tag} is not on main.")
    return commit


def rust_of(root: Path) -> str:
    """Return the Rust version that `release.yml` of a commit packs with."""
    workflow = root / ".github/workflows/release.yml"
    named = re.findall(
        r'^  RUSTUP_TOOLCHAIN: "([0-9]+\.[0-9]+\.[0-9]+)"$',
        workflow.read_text(encoding="utf-8"),
        re.M,
    )
    if len(named) != 1:
        raise Refused("release.yml of the tag names no single version of Rust.")
    return named[0]


# --- The approval -------------------------------------------------------------


def approval_problem(status: int, environment: dict) -> str | None:
    """Return why an answer of GitHub does not show an approval, or None.

    GitHub makes a missing environment, without any rule, as soon as a job
    names it. So only a required reviewer in the answer counts.
    """
    if status == 404:
        return f"The environment {ENVIRONMENT} does not exist."
    if status != 200:
        return f"GitHub did not show the environment {ENVIRONMENT}: status {status}."
    rules = environment.get("protection_rules") or []
    reviewed = any(
        rule.get("type") == "required_reviewers" and rule.get("reviewers")
        for rule in rules
    )
    if not reviewed:
        return f"The environment {ENVIRONMENT} has no required reviewer."
    return None


def read_environment(repository: str, token: str) -> tuple[int, dict]:
    api = os.environ.get("GITHUB_API_URL", "https://api.github.com")
    request = urllib.request.Request(
        f"{api}/repos/{repository}/environments/{ENVIRONMENT}",
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as answer:
            return answer.status, json.load(answer)
    except urllib.error.HTTPError as error:
        return error.code, {}


# --- The files ----------------------------------------------------------------


def wheel_name(version: str, target: str) -> str:
    return f"taflow-{version}-cp310-abi3-{WHEEL_PLATFORMS[target]}.whl"


def expected_files(version: str) -> set[str]:
    """Return the names of all files of a release."""
    wheels = {wheel_name(version, target) for target in WHEEL_PLATFORMS}
    crates = {f"{crate}-{version}.crate" for crate in CRATES}
    return wheels | crates | {f"taflow-{version}.tar.gz", *REQUIREMENT_FILES}


def requirement_files(version: str, repository: str) -> dict[str, str]:
    """Return the text of the files that `pip install -r` reads from a release.

    They have the same name in each release, so one address gives the newest one.
    Each system finds one line: that of its wheel, or else the build from the tag.
    """
    base = f"https://github.com/{repository}"
    lines, others, musl = [], [], []
    for target in WHEEL_PLATFORMS:
        name = wheel_name(version, target)
        address = f"taflow @ {base}/releases/download/v{version}/{name}"
        if WHEEL_SYSTEMS[target] is None:
            musl.append(address)
            continue
        system, machines = WHEEL_SYSTEMS[target]
        same = " or ".join(f'platform_machine == "{name}"' for name in machines)
        other = " and ".join(f'platform_machine != "{name}"' for name in machines)
        lines.append(f'{address} ; sys_platform == "{system}" and ({same})')
        others.append(f'(sys_platform != "{system}" or ({other}))')
    build = f"taflow @ git+{base}@v{version} ; {' and '.join(others)}"
    texts = ("\n".join([*lines, build]) + "\n", "\n".join(musl) + "\n")
    return dict(zip(REQUIREMENT_FILES, texts))


def checksums(paths: list[Path]) -> dict[str, str]:
    """Return the SHA-256 of each file by its name."""
    return {path.name: hashlib.sha256(path.read_bytes()).hexdigest() for path in paths}


def files_below(folder: Path) -> list[Path]:
    return sorted(path for path in folder.rglob("*") if path.is_file())


def write_sums(sums: dict[str, str]) -> str:
    return "".join(f"{digest}  {name}\n" for name, digest in sorted(sums.items()))


def read_sums(text: str) -> dict[str, str]:
    pairs = (line.split("  ", 1) for line in text.splitlines() if line)
    return {name: digest for digest, name in pairs}


def compare_files(found: dict[str, str], tested: dict[str, str]) -> None:
    """Refuse unless these are the tested files, all of them and no other."""
    problems = [f"{name} was not tested." for name in sorted(found.keys() - tested)]
    problems += [f"{name} is missing." for name in sorted(tested.keys() - found)]
    problems += [
        f"{name} is not the file that was tested: {found[name]}, not {tested[name]}."
        for name in sorted(found.keys() & tested)
        if found[name] != tested[name]
    ]
    if problems:
        raise Refused("\n".join(problems))


# --- crates.io ----------------------------------------------------------------


def crate_versions(crate: str) -> dict[str, str] | None:
    """Return the SHA-256 of each version on crates.io, or None without the crate."""
    url = f"https://index.crates.io/{crate[:2]}/{crate[2:4]}/{crate}"
    try:
        with urllib.request.urlopen(url, timeout=30) as answer:
            lines = answer.read().decode().splitlines()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise
    versions = (json.loads(line) for line in lines)
    return {version["vers"]: version["cksum"] for version in versions}


def crates_to_publish(
    version: str, sums: dict[str, str], published: dict[str, dict[str, str] | None]
) -> list[str]:
    """Return the crates that crates.io does not have in this version.

    `sums` are those of the release. Refuse for a crate that crates.io does not
    know, because it trusts no workflow for it, and for another file.
    """
    upload, problems = [], []
    for crate, there in published.items():
        file = f"{crate}-{version}.crate"
        if there is None:
            problems.append(
                f"{crate} is not on crates.io yet. Its first upload is made by "
                "hand: see docs/RELEASING.md."
            )
        elif version not in there:
            upload.append(crate)
        elif there[version] != sums[file]:
            problems.append(
                f"crates.io has another {file} than the release: "
                f"{there[version]}, not {sums[file]}. See docs/RELEASING.md."
            )
    if problems:
        raise Refused("\n".join(problems))
    return upload


# --- The GitHub release -------------------------------------------------------


def gh(*arguments: str) -> subprocess.CompletedProcess[str]:
    return _run("gh", *arguments)


def _must(result: subprocess.CompletedProcess[str]) -> str:
    if result.returncode:
        raise Refused(f"gh failed: {result.stderr.strip()}")
    return result.stdout


def publish_release(tag: str, notes: Path, files: list[Path]) -> list[str]:
    """Make the release of a tag, or finish one, and return what was uploaded.

    The release stays a draft until it holds every file. A file that is there
    already stays, unless the upload of a draft broke off or gave another one.
    """
    seen = gh("release", "view", tag, "--json", "isDraft,assets")
    if seen.returncode and "release not found" not in seen.stderr:
        _must(seen)
    if seen.returncode:
        create = ["release", "create", tag, "--draft", "--verify-tag"]
        _must(gh(*create, "--title", tag, "--notes-file", str(notes)))
        draft, assets = True, {}
    else:
        release = json.loads(seen.stdout)
        draft = release["isDraft"]
        assets = {asset["name"]: asset for asset in release["assets"]}
    sums = checksums(files)

    def is_there(name: str) -> bool:
        asset = assets.get(name)
        if asset is None:
            return False
        whole = asset["state"] == "uploaded"
        return whole and (not draft or asset["digest"] == f"sha256:{sums[name]}")

    missing = [path for path in files if not is_there(path.name)]
    if missing:
        paths = [str(path) for path in missing]
        _must(gh("release", "upload", tag, *paths, "--clobber"))
    if draft:
        _must(gh("release", "edit", tag, "--draft=false"))
    return [path.name for path in missing]


def published_files(repository: str, tag: str) -> dict[str, str]:
    """Return the SHA-256 that GitHub shows for each file of a release.

    Refuse a draft, a release that does not hold exactly the files of its
    version, and a file that no workflow uploaded: somebody replaced it by hand.
    """
    answer = gh("api", f"repos/{repository}/releases/tags/{tag}")
    if answer.returncode and "HTTP 404" in answer.stderr:
        raise Refused(f"There is no published GitHub release {tag}.")
    release = json.loads(_must(answer))
    if release["draft"] or release["tag_name"] != tag:
        raise Refused(f"There is no published GitHub release {tag}.")
    files = {asset["name"]: asset for asset in release["assets"]}
    expected = expected_files(tag.removeprefix("v"))
    problems = [
        f"{name} does not belong to the release {tag}."
        for name in sorted(files.keys() - expected)
    ]
    problems += [
        f"{name} is missing in the release {tag}."
        for name in sorted(expected - files.keys())
    ]
    for name, asset in sorted(files.items()):
        uploader = (asset["uploader"] or {}).get("login")
        if uploader != UPLOADER:
            problems.append(f"{name} was uploaded by {uploader}, not by {UPLOADER}.")
        if asset["state"] != "uploaded":
            problems.append(f"The upload of {name} did not end.")
        if not re.fullmatch(r"sha256:[0-9a-f]{64}", asset["digest"] or ""):
            problems.append(f"GitHub shows no SHA-256 for {name}.")
    if problems:
        raise Refused("\n".join(problems))
    return {name: files[name]["digest"].removeprefix("sha256:") for name in files}


def download_release(repository: str, tag: str, folder: Path) -> dict[str, str]:
    """Download the files of a release and return their SHA-256."""
    shown = published_files(repository, tag)
    options = ["--repo", repository, "--dir", str(folder)]
    _must(gh("release", "download", tag, *options))
    found = checksums(files_below(folder))
    if found != shown:
        differ = sorted(n for n in found.keys() | shown if found.get(n) != shown.get(n))
        raise Refused(
            "The download differs from what GitHub shows: " + ", ".join(differ) + "."
        )
    return found


# --- Commands -----------------------------------------------------------------


def set_output(name: str, value: str) -> None:
    """Hand a value of one or more lines to the later steps of the workflow."""
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        output.write(f"{name}<<END_OF_VALUE\n{value.rstrip()}\nEND_OF_VALUE\n")


def command_versions(options: argparse.Namespace) -> None:
    print(f"Every place says {check_versions(options.source, options.tag)}.")


def command_tag(options: argparse.Namespace) -> None:
    check_ref(os.environ["GITHUB_REF"])
    commit = commit_of_tag(options.tag)
    set_output("commit", commit)
    print(f"The tag {options.tag} is the commit {commit} of main.")


def command_download(options: argparse.Namespace) -> None:
    repository = os.environ["GITHUB_REPOSITORY"]
    sums = write_sums(download_release(repository, options.tag, options.to))
    set_output("sums", sums)
    print(f"The files of the release {options.tag}:\n{sums}", end="")


def command_registry(options: argparse.Namespace) -> None:
    version = check_versions(options.source)
    if options.registry == "PyPI":
        print(
            "::notice::Nobody can ask PyPI before the upload whether it trusts "
            "this workflow. Look at the publisher before you approve: see "
            "docs/RELEASING.md."
        )
        return
    sums = read_sums(os.environ["SUMS"])
    published = {crate: crate_versions(crate) for crate in CRATES}
    upload = " ".join(crates_to_publish(version, sums, published))
    if upload:
        print(f"To publish: {upload}.")
    else:
        print(f"::notice::crates.io has {version} of every crate already.")
    set_output("upload", upload)
    set_output("rust", rust_of(options.source))


def command_environment(options: argparse.Namespace) -> None:
    answer = read_environment(
        os.environ["GITHUB_REPOSITORY"], os.environ["GITHUB_TOKEN"]
    )
    problem = approval_problem(*answer)
    if problem is None:
        print(f"The environment {ENVIRONMENT} asks a reviewer.")
        if answer[1].get("can_admins_bypass"):
            print(
                "::warning::An administrator can skip the approval: see "
                "docs/RELEASING.md."
            )
    elif options.report:
        print(f"::notice::A release would stop here. {problem}")
    else:
        raise Refused(f"{problem} Nothing was published. See docs/RELEASING.md.")


def command_requirements(options: argparse.Namespace) -> None:
    files = requirement_files(check_versions(), os.environ["GITHUB_REPOSITORY"])
    for name, text in files.items():
        (options.to / name).write_text(text, encoding="utf-8")
        print(f"{name}:\n{text}", end="")


def command_record(options: argparse.Namespace) -> None:
    options.to.parent.mkdir(parents=True, exist_ok=True)
    options.to.write_text(write_sums(checksums(options.files)), encoding="utf-8")
    print(options.to.read_text(encoding="utf-8"), end="")


def command_collect(options: argparse.Namespace) -> None:
    version = check_versions()
    tested: dict[str, str] = {}
    for record in files_below(options.records):
        tested |= read_sums(record.read_text(encoding="utf-8"))
    found = checksums(files_below(options.files))
    compare_files(found, tested)
    # The same comparison finds a target that nobody built.
    compare_files(dict.fromkeys(found, ""), dict.fromkeys(expected_files(version), ""))
    set_output("sums", write_sums(found))
    print(write_sums(found), end="")


def command_compare(options: argparse.Namespace) -> None:
    tested = read_sums(os.environ["SUMS"])
    if options.only:
        tested = {n: d for n, d in tested.items() if n.endswith(tuple(options.only))}
    found = checksums(options.files)
    compare_files(found, tested)
    print(f"The {len(found)} files are those that were tested.")


def command_github_release(options: argparse.Namespace) -> None:
    version = check_versions(tag=options.tag)
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    notes = Path(os.environ["RUNNER_TEMP"]) / "release-notes.md"
    notes.write_text(
        release_notes(changelog, version, os.environ["GITHUB_REPOSITORY"]),
        encoding="utf-8",
    )
    uploaded = publish_release(options.tag, notes, options.files)
    print(f"Uploaded: {' '.join(uploaded) or 'nothing, all files were there'}.")


def main(arguments: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(required=True)

    def command(name: str, run) -> argparse.ArgumentParser:
        added = commands.add_parser(name)
        added.set_defaults(run=run)
        return added

    def add_source(parser: argparse.ArgumentParser) -> None:
        parser.add_argument(
            "--source", type=Path, default=ROOT, help="the checkout to read"
        )

    compared = command("versions", command_versions)
    compared.add_argument("--tag")
    add_source(compared)
    command("tag", command_tag).add_argument("--tag", required=True)
    download = command("download", command_download)
    download.add_argument("--tag", required=True)
    download.add_argument("--to", type=Path, required=True)
    registry = command("registry", command_registry)
    registry.add_argument("--registry", choices=REGISTRIES, required=True)
    add_source(registry)
    command("environment", command_environment).add_argument(
        "--report", action="store_true", help="say what is wrong and go on"
    )
    requirements = command("requirements", command_requirements)
    requirements.add_argument("--to", type=Path, required=True)
    record = command("record", command_record)
    record.add_argument("--to", type=Path, required=True)
    record.add_argument("files", type=Path, nargs="+")
    collect = command("collect", command_collect)
    collect.add_argument("--files", type=Path, required=True)
    collect.add_argument("--records", type=Path, required=True)
    compare = command("compare", command_compare)
    compare.add_argument("--only", nargs="+", help="the endings that count here")
    compare.add_argument("--files", type=Path, nargs="+", required=True)
    release = command("github-release", command_github_release)
    release.add_argument("--tag", required=True)
    release.add_argument("files", type=Path, nargs="+")
    options = parser.parse_args(arguments)
    try:
        options.run(options)
    except Refused as refusal:
        for line in str(refusal).splitlines():
            print(f"::error::{line}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
