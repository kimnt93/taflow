"""The rules of `.github/workflows`: what may start, write and publish, and when.

Every rule holds for every file there. The tables below are the only exceptions,
so a new workflow, job or right to write fails until somebody adds it to them.
"""

import os
import re
import shlex
import shutil
import subprocess
import sys

import left_out
import pytest
import release_checks as checks
import yaml
from release_checks import ROOT

PATHS = {path.stem: path for path in (ROOT / ".github/workflows").iterdir()}
TEXTS = {name: path.read_text(encoding="utf-8") for name, path in PATHS.items()}
WORKFLOWS = {name: yaml.safe_load(text) for name, text in TEXTS.items()}

# YAML reads the key `on` as true.
TRIGGERS = {
    "ci": {"pull_request", "push"},
    "nightly": {"pull_request", "schedule", "workflow_dispatch"},
    "publish": {"workflow_dispatch"},
    "release": {"pull_request", "push", "workflow_dispatch"},
}
# The jobs that send files out, and the one right to write that each has.
PUBLISHING = {
    ("publish", "pypi"): "id-token",
    ("publish", "crates-io"): "id-token",
    ("release", "github-release"): "contents",
}
# Text that somebody outside the repository, or by hand, can choose.
OUTSIDE = re.compile(
    r"\binputs\b|github\.(head_ref|ref_name|ref\b|event\.)|github\[|toJSON", re.I
)
SENDS = re.compile(
    r"pypi-publish|crates-io-auth|release_checks\.py github-release|"
    r"cargo publish(?! --dry-run)|cargo login|CARGO_REGISTRY_TOKEN|twine|"
    r"uv publish|maturin (publish|upload)|"
    r"\bgh (api|issue|pr|release|workflow)|\bgit push|-X *(POST|PUT|PATCH)"
)
EVERY = pytest.mark.parametrize("name", sorted(PATHS))
JOB = pytest.mark.parametrize(("name", "job"), sorted(PUBLISHING))


def jobs(name):
    return WORKFLOWS[name]["jobs"]


def steps(name):
    return [
        (job, step) for job, content in jobs(name).items() for step in content["steps"]
    ]


def text_of(value):
    """Return every text in a part of a workflow, one below the other.

    `str` would write a line break as a letter, and `gh` after it begins no word.
    """
    if isinstance(value, dict):
        value = [*value, *value.values()]
    if isinstance(value, list):
        return "\n".join(map(text_of, value))
    return str(value)


def commands(name, job):
    return [step.get("run", "") for step in jobs(name)[job]["steps"]]


def place(name, job, text):
    """Return the number of the one step whose command has a text."""
    (number,) = (n for n, run in enumerate(commands(name, job)) if text in run)
    return number


def runs(condition, event, ref, **values):
    """Work out an `if` of the workflows; without one the answer is yes."""
    values |= {"github.event_name": event, "github.ref": ref}
    for clause in condition.split(" && ") if condition else []:
        if start := re.fullmatch(r"startsWith\(([\w.]+), '([^']+)'\)", clause):
            holds = values[start[1]].startswith(start[2])
        elif asked := re.fullmatch(r"([\w.]+) (==|!=) '([^']+)'", clause):
            holds = (values[asked[1]] == asked[3]) == (asked[2] == "==")
        elif re.fullmatch(r"needs\.check\.outputs\.\w+", clause):
            holds = bool(values[clause])
        else:
            raise AssertionError(f"this test cannot read: {clause}")
        if not holds:
            return False
    return True


# --- What starts a workflow, and what it publishes ----------------------------


def test_every_workflow_is_in_the_table():
    assert all(path.suffix == ".yml" for path in PATHS.values())
    assert set(PATHS) == set(TRIGGERS)


@EVERY
def test_nothing_else_starts_a_workflow(name):
    triggers = WORKFLOWS[name][True]
    assert set(triggers) == TRIGGERS[name]
    pushed = {"ci": {"branches": ["main"]}, "release": {"tags": ["v*"]}}
    assert triggers.get("push") == pushed.get(name)


@pytest.mark.parametrize(
    ("event", "ref", "publishes"),
    [
        ("push", "refs/tags/v0.2.0", True),
        ("push", "refs/tags/0.2.0", False),
        ("push", "refs/heads/main", False),
        ("push", "refs/heads/v0.2.0", False),
        ("workflow_dispatch", "refs/heads/main", False),
        ("workflow_dispatch", "refs/tags/v0.2.0", False),
        ("pull_request", "refs/pull/1/merge", False),
    ],
)
def test_only_a_pushed_version_tag_makes_the_github_release(event, ref, publishes):
    condition = jobs("release")["github-release"]["if"]
    assert runs(condition, event, ref) is publishes


@pytest.mark.parametrize(
    ("registry", "waiting", "started"),
    [
        ("PyPI", "", {"pypi"}),
        ("crates.io", "taflow", {"crates-io"}),
        ("crates.io", "", set()),
        ("another", "taflow", set()),
    ],
)
def test_one_registry_is_chosen_by_hand(registry, waiting, started):
    values = {"inputs.registry": registry, "needs.check.outputs.upload": waiting}
    event = ("workflow_dispatch", checks.MAIN)
    assert started == {
        job
        for job, content in jobs("publish").items()
        if job != "check" and runs(content["if"], *event, **values)
    }
    inputs = WORKFLOWS["publish"][True]["workflow_dispatch"]["inputs"]
    assert set(inputs) == {"tag", "registry"}
    assert inputs["registry"]["type"] == "choice"
    assert inputs["registry"]["options"] == list(checks.REGISTRIES)
    assert all(entry["required"] is True for entry in inputs.values())
    # A default would be sent by somebody who only wanted to look.
    assert not any("default" in entry for entry in inputs.values())


def test_two_runs_for_one_registry_do_not_overlap():
    assert WORKFLOWS["publish"]["concurrency"] == {
        "group": "publish-${{ inputs.registry }}",
        "cancel-in-progress": False,
    }


# --- The approval, and what must hold before it --------------------------------


@JOB
def test_a_publishing_job_waits_for_the_approval_and_for_every_other_job(name, job):
    content = jobs(name)[job]
    assert content["environment"] == checks.ENVIRONMENT
    others = {other for other in jobs(name) if (name, other) not in PUBLISHING}
    needs = content["needs"]
    assert others == set([needs] if isinstance(needs, str) else needs)


@EVERY
def test_no_job_goes_on_after_a_failure(name):
    # These would run a job or a step after one that failed.
    goes_on = re.compile(r"\b(always|failure|cancelled|success)\s*\(")
    for job, content in jobs(name).items():
        assert "continue-on-error" not in content, job
        assert not goes_on.search(str(content.get("if"))), job
        assert (name, job) in PUBLISHING or "if" not in content, job
    for job, step in steps(name):
        assert "continue-on-error" not in step, job
        assert not goes_on.search(str(step.get("if"))), job


@EVERY
def test_only_the_publishing_jobs_name_the_environment_or_send_files(name):
    for job, content in jobs(name).items():
        if (name, job) in PUBLISHING:
            assert SENDS.search(text_of(content["steps"])), job
        else:
            assert "environment" not in content, job
            assert not SENDS.search(text_of(content["steps"])), job


def test_the_approval_is_checked_before_the_builds_and_before_each_upload():
    """Without rights to write, and by a step that can stop the release."""
    for name, job in (
        ("release", "check"),
        ("release", "collect"),
        ("publish", "check"),
    ):
        (step,) = (
            step
            for step in jobs(name)[job]["steps"]
            if step.get("run", "").endswith("release_checks.py environment")
        )
        assert runs(step.get("if"), "push", "refs/tags/v0.2.0")
        assert name == "release" or "if" not in step
    for job, content in jobs("release").items():
        needs = content.get("needs", [])
        assert job == "check" or "check" in needs or "wheel" in needs, job


def test_the_tag_is_compared_before_the_builds():
    command = 'python3 tests/release/release_checks.py versions --tag "$TAG"'
    assert command in commands("release", "check")


def test_a_later_upload_checks_the_tag_then_the_release_then_the_registry():
    order = [
        'release_checks.py tag --tag "$TAG"',
        'release_checks.py versions --tag "$TAG" --source source',
        'release_checks.py download --tag "$TAG" --to dist',
        'release_checks.py registry --registry "$REGISTRY" --source source',
    ]
    places = [place("publish", "check", command) for command in order]
    assert places == sorted(places)
    content = jobs("publish")["check"]["steps"]
    assert not any("if" in step for step in content)
    # Nothing but the checkout of main comes before the check of the tag.
    assert places[0] == 1
    assert "ref" not in content[0]["with"]
    assert content[0]["with"]["fetch-depth"] == 0
    assert content[places[0]]["id"] == "tag"
    # Another ref than the commit that was checked could move meanwhile.
    refs = [s["with"]["ref"] for _, s in steps("publish") if "ref" in s.get("with", {})]
    assert refs == [
        "${{ steps.tag.outputs.commit }}",
        "${{ needs.check.outputs.commit }}",
    ]


@JOB
def test_the_files_are_compared_after_the_approval_and_before_the_upload(name, job):
    compare = place(name, job, "release_checks.py compare")
    content = jobs(name)[job]["steps"]
    source = "collect" if name == "release" else "check"
    sums = {"SUMS": "${{ needs.%s.outputs.sums }}" % source}
    assert content[compare]["env"] == sums
    sending = [n for n, step in enumerate(content) if SENDS.search(text_of(step))]
    assert compare < min(sending)
    if job != "crates-io":
        assert "if" not in content[compare]


def test_a_later_upload_builds_nothing():
    builds = r"maturin|uv build|build --|cargo (build|install|test)|python3? -m build"
    for job, step in steps("publish"):
        assert not re.search(builds, text_of(step)), job
    # cargo packs a crate again to send it, from the tag and with its Rust.
    assert "cargo" not in str(jobs("publish")["pypi"])
    crates = jobs("publish")["crates-io"]
    assert crates["env"] == {"RUSTUP_TOOLCHAIN": "${{ needs.check.outputs.rust }}"}
    assert "RUSTUP_TOOLCHAIN" not in WORKFLOWS["publish"]["env"]
    for step in crates["steps"]:
        if "cargo" in step.get("run", ""):
            assert step["working-directory"] == "source"
            assert step["if"] == "steps.crates.outputs.upload"


@pytest.mark.parametrize("name", ["publish", "release"])
def test_the_files_come_only_from_this_run(name):
    """An artifact of another run or repository would have other files."""
    for job, step in steps(name):
        if "download-artifact" in step.get("uses", ""):
            assert not {"run-id", "repository", "github-token"} & set(step["with"]), job


# --- Rights, secrets and text from outside ------------------------------------


@EVERY
def test_only_the_publishing_jobs_may_write(name):
    assert WORKFLOWS[name]["permissions"] == {"contents": "read"}
    for job, content in jobs(name).items():
        rights = content.get("permissions", {})
        assert isinstance(rights, dict), job  # not `write-all`
        writes = {right for right, level in rights.items() if level != "read"}
        right = PUBLISHING.get((name, job))
        assert writes == ({right} if right else set()), job


@EVERY
def test_no_workflow_has_a_secret(name):
    """The token of the run is `github.token`, with the rights above."""
    assert not re.search(r"\bsecrets\b", TEXTS[name].replace("needs no secret", ""))


@EVERY
def test_every_action_and_image_is_pinned(name):
    actions = re.findall(r"\buses: (\S+)(.*)", TEXTS[name])
    assert len(actions) >= 2
    for action, comment in actions:
        assert re.fullmatch(r"[\w.-]+/[\w.-]+@[0-9a-f]{40}", action), action
        assert re.fullmatch(r" # v\d+\.\d+\.\d+", comment), action
    images = set()
    for content in jobs(name).values():
        # A job that is a workflow of another file would escape these rules.
        assert "uses" not in content
        assert "services" not in content
        rows = content.get("strategy", {}).get("matrix", {}).get("include", [])
        images |= {row["container"] for row in rows if "container" in row}
        assert content.get("container") in (None, "${{ matrix.container }}")
    assert len(images) == (3 if name == "release" else 0)
    for image in images:
        assert re.search(r"@sha256:[0-9a-f]{64}$", image), image


def test_an_action_has_one_version_in_all_workflows():
    actions = {
        tuple(action.split("@"))
        for text in TEXTS.values()
        for action in re.findall(r"\buses: (\S+)", text)
    }
    assert len(actions) == len({action for action, _ in actions})


@EVERY
def test_no_checkout_leaves_its_token_behind(name):
    checkouts = [s for _, s in steps(name) if "actions/checkout" in s.get("uses", "")]
    assert len(checkouts) >= len(jobs(name))
    for step in checkouts:
        assert step["with"]["persist-credentials"] is False


@EVERY
def test_no_text_from_outside_is_pasted_into_a_command(name):
    for job, step in steps(name):
        assert "${{" not in step.get("run", ""), job
        assert "shell" not in step, job
        # An input of an action can be a command too.
        assert not OUTSIDE.search(text_of(step.get("with", {}))), job
    for content in [WORKFLOWS[name], *jobs(name).values()]:
        assert not OUTSIDE.search(text_of(content.get("env", {})))
        assert content.get("defaults", {}) in ({}, {"run": {"shell": "bash"}})


def test_a_typed_text_is_only_a_quoted_variable():
    """`inputs` stands in an `env`, and the shell never splits its value."""
    for name in ("nightly", "publish"):
        typed = set()
        for job, step in steps(name):
            for key, value in step.get("env", {}).items():
                if OUTSIDE.search(str(value)):
                    typed.add(value)
                    assert set(re.findall(rf".\$\{{?{key}\b.", step["run"])) == {
                        f'"${key}"'
                    }, job
        assert typed == {
            "${{ inputs.%s }}" % entry
            for entry in WORKFLOWS[name][True]["workflow_dispatch"]["inputs"]
        }


def test_the_upload_to_pypi_sends_only_the_files():
    (options,) = (
        step["with"]
        for _, step in steps("publish")
        if "pypi-publish" in step.get("uses", "")
    )
    assert options == {
        "packages-dir": "dist",
        "attestations": False,
        "skip-existing": True,
    }


# --- The files for pip and uv -------------------------------------------------

VERSION = checks.versions()["pyproject.toml"]


def run_step(folder, name, job, text, **variables):
    """Run the command of a step as the workflow does, with the script beside it."""
    shell = shutil.which("bash")
    if shell is None:
        pytest.skip("the workflow uses bash")
    script = folder / "tests/release/release_checks.py"
    if not script.exists():
        shutil.copytree(ROOT / "tests/release", script.parent)
        manifests = [p.relative_to(ROOT) for p in ROOT.glob("crates/*/Cargo.toml")]
        roots = [
            "pyproject.toml",
            "Cargo.toml",
            "Cargo.lock",
            "uv.lock",
            "CHANGELOG.md",
        ]
        for file in [*roots, "python/taflow/__init__.py", *manifests]:
            (folder / file).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / file, folder / file)
    # The runner has a python3; here it is the Python of the tests.
    (folder / "bin").mkdir(exist_ok=True)
    python = folder / "bin/python3"
    if not python.exists():
        script_text = f'#!/bin/sh\nexec {shlex.quote(sys.executable)} "$@"\n'
        python.write_text(script_text, newline="\n")
        python.chmod(0o755)
    path = f"{folder / 'bin'}{os.pathsep}{os.environ['PATH']}"
    return subprocess.run(
        [
            shell,
            "-e",
            "-o",
            "pipefail",
            "-c",
            commands(name, job)[place(name, job, text)],
        ],
        cwd=folder,
        env=os.environ | {"PATH": path} | variables,
        capture_output=True,
        text=True,
    )


def fill(folder, names):
    folder.mkdir()
    for name in names:
        (folder / name).write_text(name)


def names_in(folder):
    return {path.name for path in folder.iterdir()}


def test_the_release_writes_the_files_for_pip_before_it_compares(tmp_path):
    """The steps of the job run on the built files, up to the sums of the release."""
    write = place("release", "collect", "release_checks.py requirements")
    compare = place("release", "collect", "release_checks.py collect")
    content = jobs("release")["collect"]["steps"]
    downloads = [
        n
        for n, step in enumerate(content)
        if "download-artifact" in step.get("uses", "")
    ]
    assert max(downloads) < write < compare
    assert "if" not in content[write]

    built = checks.expected_files(VERSION) - set(checks.REQUIREMENT_FILES)
    fill(tmp_path / "dist", built)
    records = checks.write_sums(checks.checksums(checks.files_below(tmp_path / "dist")))
    (tmp_path / "tested").mkdir()
    (tmp_path / "tested/built.txt").write_text(records)
    output = {"GITHUB_OUTPUT": str(tmp_path / "output"), "GITHUB_REPOSITORY": "a/b"}
    early = run_step(tmp_path, "release", "collect", "py collect", **output)
    assert early.returncode == 1
    for name in checks.REQUIREMENT_FILES:
        assert f"::error::{name} is missing." in early.stdout
    done = run_step(tmp_path, "release", "collect", "py requirements", **output)
    assert done.returncode == 0, done.stdout + done.stderr
    assert names_in(tmp_path / "dist") == checks.expected_files(VERSION)
    done = run_step(tmp_path, "release", "collect", "py collect", **output)
    assert done.returncode == 0, done.stdout + done.stderr
    for name in checks.REQUIREMENT_FILES:
        assert f"  {name}\n" in (tmp_path / "output").read_text()
        text = (tmp_path / "dist" / name).read_text()
        (tmp_path / "dist" / name).write_text(text.replace("a/b", "a/c"))
        done = run_step(tmp_path, "release", "collect", "py collect", **output)
        assert done.returncode == 1
        assert f"::error::{name} is not the file that was tested" in done.stdout
        (tmp_path / "dist" / name).write_text(text)


def test_pypi_gets_the_wheels_and_the_source_package_only(tmp_path):
    """The other files of the release are left out before the comparison."""
    every = checks.expected_files(VERSION)
    fill(tmp_path / "dist", every)
    sums = checks.write_sums(checks.checksums(checks.files_below(tmp_path / "dist")))
    done = run_step(tmp_path, "publish", "pypi", "py compare", SUMS=sums)
    assert done.returncode == 0, done.stdout + done.stderr
    left = names_in(tmp_path / "dist")
    assert left == {name for name in every if name.endswith((".whl", ".tar.gz"))}
    assert len(left) == 7
    # A file for pip that stays would stop the job.
    (tmp_path / "dist/taflow.txt").write_text("taflow.txt")
    (tmp_path / "dist/taflow-musl.txt").write_text("taflow-musl.txt")
    for crate in every - left - set(checks.REQUIREMENT_FILES):
        (tmp_path / "dist" / crate).write_text(crate)
    command = commands("publish", "pypi")[place("publish", "pypi", "py compare")]
    old = command.replace(" dist/taflow.txt dist/taflow-musl.txt", "")
    assert old != command
    done = subprocess.run(
        [shutil.which("bash"), "-e", "-c", old],
        cwd=tmp_path,
        env=os.environ
        | {"PATH": f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}", "SUMS": sums},
        capture_output=True,
        text=True,
    )
    assert done.returncode == 1
    assert "::error::taflow.txt was not tested." in done.stdout


def test_the_job_for_crates_io_never_sees_the_files_for_pip():
    content = text_of(jobs("publish")["crates-io"]["steps"])
    assert "dist" not in content
    assert "download-artifact" not in content
    assert "--only .crate --files target/package/*.crate" in " ".join(
        content.replace("\\\n", " ").split()
    )


# --- The nightly run ----------------------------------------------------------


def test_the_nightly_run_starts_each_night_beside_the_full_hour():
    triggers = WORKFLOWS["nightly"][True]
    ((entry,),) = (triggers["schedule"],)
    minute, hour, *days = entry["cron"].split()
    assert 0 < int(minute) < 60
    assert 0 <= int(hour) < 24
    assert days == ["*", "*", "*"]
    assert triggers["pull_request"]["paths"] == [
        ".github/workflows/nightly.yml",
        "tests/differential/**",
    ]
    seed = triggers["workflow_dispatch"]["inputs"]["seed"]
    assert seed["required"] is False


def test_the_nightly_run_sends_nothing():
    (content,) = jobs("nightly").values()
    assert content["timeout-minutes"] <= 30
    assert "permissions" not in content
    actions = {
        step["uses"].split("@")[0] for step in content["steps"] if "uses" in step
    }
    assert actions == {"actions/checkout", "astral-sh/setup-uv"}
    assert "github.token" not in TEXTS["nightly"]
    (last,) = (s for s in content["steps"] if "nightly.py" in s.get("run", ""))
    assert shlex.split(last["run"])[1:] == [
        "tests/differential/nightly.py",
        "--seed",
        "$SEED",
    ]
    assert last["env"] == {"SEED": "${{ inputs.seed }}"}


# --- The targets --------------------------------------------------------------


def test_every_target_is_built_and_tested():
    def targets(job):
        return [
            row["target"]
            for row in jobs("release")[job]["strategy"]["matrix"]["include"]
        ]

    assert targets("wheel") == list(checks.WHEEL_PLATFORMS)
    assert targets("test") == [*checks.WHEEL_PLATFORMS, "source"]


LISTS = sorted((ROOT / "tests/release/left_out").glob("*.txt"))


def test_only_the_arm_targets_leave_tests_out():
    rows = jobs("release")["test"]["strategy"]["matrix"]["include"]
    lists = {row["target"]: row["left_out"] for row in rows if "left_out" in row}
    assert set(lists) == {"linux-aarch64", "macos-arm64"}
    assert set(lists.values()) == {str(p.relative_to(ROOT).as_posix()) for p in LISTS}
    assert all(path.endswith(f"/{name}.txt") for name, path in lists.items())


def collect(names, path):
    """Let pytest collect the files of `names` and leave out those of `path`."""
    files = sorted({name.partition("::")[0] for name in names})
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-q", "--collect-only", "-p"]
        + ["no:cacheprovider", "-p", "left_out", "--left-out", str(path), *files],
        capture_output=True,
        text=True,
        cwd=ROOT,
        env=os.environ | {"PYTHONPATH": str(ROOT / "tests/release")},
    )


@pytest.mark.parametrize("path", LISTS, ids=lambda path: path.stem)
def test_each_left_out_test_exists_and_compares_with_talib(path):
    pytest.importorskip("talib")
    names = left_out.read_names(path)
    assert len(names) == len(set(names))
    for name in names:
        assert "talib" in name or "known_failure" in name
        assert not name.startswith("tests/api/")
    run = collect(names, path)
    assert run.returncode == 0, run.stdout + run.stderr
    assert f"({len(names)} deselected)" in run.stdout
    assert not set(names) & set(run.stdout.splitlines())


def test_a_name_without_its_test_stops_the_run(tmp_path):
    path = tmp_path / "list.txt"
    here = "tests/release/test_workflow.py"
    path.write_text(f"# why\n{here}::test_every_target\n")
    run = collect([here], path)
    assert run.returncode == 4
    assert "names no test" in run.stderr
