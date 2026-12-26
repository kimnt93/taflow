#!/usr/bin/env python3
"""The decisions of the release workflow, as one command for each of its steps.

`.github/workflows/release.yml` calls this file, and `test_release_checks.py`
tests it. It needs only the standard library. A refusal is one plain sentence
for each reason, and exit code 1.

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
SECTION = re.compile(r"^## \[(?P<name>[^\]]+)\](?: - (?P<date>.*))?$", re.M)
RELATIVE_LINK = re.compile(r"\]\((?![a-z]+:|#)([^)]+)\)")


class Refused(Exception):
    """The release must not go on; the text says why."""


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


def expected_files(version: str) -> set[str]:
    """Return the names of all files of a release."""
    wheels = {
        f"taflow-{version}-cp310-abi3-{platform}.whl"
        for platform in WHEEL_PLATFORMS.values()
    }
    crates = {f"{crate}-{version}.crate" for crate in CRATES}
    return wheels | crates | {f"taflow-{version}.tar.gz"}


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


def crate_versions(crate: str) -> set[str] | None:
    """Return the versions on crates.io, or None when the crate is not there."""
    url = f"https://index.crates.io/{crate[:2]}/{crate[2:4]}/{crate}"
    try:
        with urllib.request.urlopen(url, timeout=30) as answer:
            lines = answer.read().decode().splitlines()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise
    return {json.loads(line)["vers"] for line in lines}


def crates_to_publish(
    version: str, published: dict[str, set[str] | None]
) -> tuple[list[str], list[str]]:
    """Return the crates that the workflow uploads, and a message for the others."""
    upload, messages = [], []
    for crate, there in published.items():
        if there is None:
            messages.append(
                f"::warning::{crate} is not on crates.io yet. Its first upload is "
                "made by hand: see docs/RELEASING.md."
            )
        elif version in there:
            messages.append(f"::notice::{crate} {version} is on crates.io already.")
        else:
            upload.append(crate)
    return upload, messages


# --- The GitHub release -------------------------------------------------------


def gh(*arguments: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["gh", *arguments], capture_output=True, text=True, check=False
    )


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


# --- Commands -----------------------------------------------------------------


def set_output(name: str, value: str) -> None:
    """Hand a value of one or more lines to the later steps of the workflow."""
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        output.write(f"{name}<<END_OF_VALUE\n{value.rstrip()}\nEND_OF_VALUE\n")


def command_versions(options: argparse.Namespace) -> None:
    print(f"Every place says {check_versions(tag=options.tag)}.")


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


def command_crates(options: argparse.Namespace) -> None:
    published = {crate: crate_versions(crate) for crate in CRATES}
    upload, messages = crates_to_publish(check_versions(), published)
    print(*messages, sep="\n")
    print(f"To publish: {' '.join(upload) or 'nothing'}.")
    set_output("upload", " ".join(upload))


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

    command("versions", command_versions).add_argument("--tag")
    command("environment", command_environment).add_argument(
        "--report", action="store_true", help="say what is wrong and go on"
    )
    record = command("record", command_record)
    record.add_argument("--to", type=Path, required=True)
    record.add_argument("files", type=Path, nargs="+")
    collect = command("collect", command_collect)
    collect.add_argument("--files", type=Path, required=True)
    collect.add_argument("--records", type=Path, required=True)
    compare = command("compare", command_compare)
    compare.add_argument("--only", nargs="+", help="the endings that count here")
    compare.add_argument("--files", type=Path, nargs="+", required=True)
    command("crates", command_crates)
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
