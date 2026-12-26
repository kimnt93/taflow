"""The rules of `.github/workflows/release.yml`: what may publish, and when."""

import os
import re
import subprocess
import sys

import left_out
import pytest
import release_checks as checks
import yaml
from release_checks import ROOT

PATH = ROOT / ".github/workflows/release.yml"
TEXT = PATH.read_text(encoding="utf-8")
WORKFLOW = yaml.safe_load(TEXT)
TRIGGERS = WORKFLOW[True]  # YAML reads the key `on` as true.
JOBS = WORKFLOW["jobs"]
PUBLISHING = {"pypi", "crates-io", "github-release"}
STEPS = [(name, step) for name, job in JOBS.items() for step in job["steps"]]


def runs(condition, event, ref):
    """Work out an `if` of the workflow; without one the answer is yes."""
    for clause in condition.split(" && ") if condition else []:
        if start := re.fullmatch(r"startsWith\(github\.ref, '([^']+)'\)", clause):
            holds = ref.startswith(start[1])
        elif asked := re.fullmatch(r"github\.event_name (==|!=) '(\w+)'", clause):
            holds = (event == asked[2]) == (asked[1] == "==")
        else:
            raise AssertionError(f"this test cannot read: {clause}")
        if not holds:
            return False
    return True


@pytest.mark.parametrize("job", sorted(PUBLISHING))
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
def test_only_a_pushed_version_tag_publishes(job, event, ref, publishes):
    assert runs(JOBS[job]["if"], event, ref) is publishes


def test_the_triggers_are_tags_a_manual_run_and_pull_requests():
    assert set(TRIGGERS) == {"push", "workflow_dispatch", "pull_request"}
    assert TRIGGERS["push"] == {"tags": ["v*"]}


@pytest.mark.parametrize("job", sorted(PUBLISHING))
def test_a_publishing_job_waits_for_the_approval_and_for_every_other_job(job):
    assert JOBS[job]["environment"] == checks.ENVIRONMENT
    assert set(JOBS[job]["needs"]) == set(JOBS) - PUBLISHING
    # always() or failure() would run it after a job that failed.
    assert not re.search(r"always|failure|cancelled|success", JOBS[job]["if"])


def test_no_job_goes_on_after_a_failure():
    for name, job in JOBS.items():
        assert "continue-on-error" not in job, name
        assert name in PUBLISHING or "if" not in job, name
    for name, step in STEPS:
        assert "continue-on-error" not in step, name


def test_only_the_publishing_jobs_may_write():
    assert WORKFLOW["permissions"] == {"contents": "read"}
    writes = {
        name: {right for right, level in rights.items() if level != "read"}
        for name, job in JOBS.items()
        if (rights := job.get("permissions", {}))
    }
    assert {name: rights for name, rights in writes.items() if rights} == {
        "pypi": {"id-token"},
        "crates-io": {"id-token"},
        "github-release": {"contents"},
    }


def test_only_the_publishing_jobs_name_the_environment_or_send_files():
    sends = re.compile(
        r"gh-action-pypi-publish|crates-io-auth-action|github-release|"
        r"cargo publish(?! --dry-run)|twine|uv publish|maturin (publish|upload)"
    )
    for name, job in JOBS.items():
        if name in PUBLISHING:
            assert sends.search(str(job["steps"])), name
        else:
            assert "environment" not in job, name
            assert not sends.search(str(job["steps"])), name


def test_the_approval_is_checked_before_the_builds_and_before_the_upload():
    """Without rights to write, and by a step that can stop the release."""
    for name in ("check", "collect"):
        (step,) = (
            step
            for step in JOBS[name]["steps"]
            if step.get("run", "").endswith("release_checks.py environment")
        )
        assert runs(step.get("if"), "push", "refs/tags/v0.2.0")
    for name, job in JOBS.items():
        needs = job.get("needs", [])
        assert name == "check" or "check" in needs or "wheel" in needs, name


def test_the_tag_is_compared_before_the_builds():
    commands = [step.get("run", "") for step in JOBS["check"]["steps"]]
    assert 'python3 tests/release/release_checks.py versions --tag "$TAG"' in commands


def test_every_action_and_image_is_pinned():
    actions = re.findall(r"uses: (\S+)(.*)", TEXT)
    assert len(actions) >= 8
    for action, comment in actions:
        assert re.fullmatch(r"[\w.-]+/[\w.-]+@[0-9a-f]{40}", action), action
        assert re.fullmatch(r" # v\d+\.\d+\.\d+", comment), action
    images = {
        row["container"]
        for job in ("wheel", "test")
        for row in JOBS[job]["strategy"]["matrix"]["include"]
        if "container" in row
    }
    assert len(images) == 3
    for image in images:
        assert re.search(r"@sha256:[0-9a-f]{64}$", image), image


def test_the_upload_to_pypi_sends_only_the_files():
    (options,) = (s["with"] for _, s in STEPS if "pypi-publish" in s.get("uses", ""))
    assert options["attestations"] is False
    assert options["skip-existing"] is True


def test_no_checkout_leaves_its_token_behind():
    checkouts = [s for _, s in STEPS if "actions/checkout" in s.get("uses", "")]
    assert len(checkouts) == len(JOBS)
    for step in checkouts:
        assert step["with"]["persist-credentials"] is False


def test_no_text_from_outside_is_pasted_into_a_command():
    for name, step in STEPS:
        assert "${{" not in step.get("run", ""), name


def test_every_target_is_built_and_tested():
    def targets(job):
        return [row["target"] for row in JOBS[job]["strategy"]["matrix"]["include"]]

    assert targets("wheel") == list(checks.WHEEL_PLATFORMS)
    assert targets("test") == [*checks.WHEEL_PLATFORMS, "source"]


LISTS = sorted((ROOT / "tests/release/left_out").glob("*.txt"))


def test_only_the_arm_targets_leave_tests_out():
    rows = JOBS["test"]["strategy"]["matrix"]["include"]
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
