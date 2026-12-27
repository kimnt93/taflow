"""The nightly run has new seeds each night and says how to replay one."""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import nightly
import pytest

COMMIT = "0123456789abcdef0123456789abcdef01234567"


def test_a_repeated_run_has_the_seeds_of_the_first() -> None:
    assert nightly.choose_seeds("51936198679") == nightly.choose_seeds(
        "51936198679"
    )
    assert len(set(nightly.choose_seeds("51936198679"))) == nightly.SEEDS


def test_two_runs_share_no_seed() -> None:
    one, two = (
        set(nightly.choose_seeds(run))
        for run in ("51936198679", "51936198680")
    )
    assert not one & two


def test_a_given_seed_runs_alone() -> None:
    assert nightly.choose_seeds("51936198679", "7") == [7]


@pytest.mark.parametrize(
    "text", ["-1", "7;id", "$(id)", "1.5", "seven", " 7", "7\n", "²", "9" * 19]
)
def test_a_text_that_is_no_seed_is_refused(text: str) -> None:
    with pytest.raises(ValueError, match="is no seed"):
        nightly.choose_seeds("1", text)


@pytest.fixture
def summary(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    path = tmp_path / "summary.md"
    monkeypatch.setenv("GITHUB_STEP_SUMMARY", str(path))
    monkeypatch.setenv("GITHUB_RUN_ID", "100")
    monkeypatch.setenv("GITHUB_SHA", COMMIT)
    return path


def _suite(*failing: int):
    def run(seed: int) -> subprocess.CompletedProcess[str]:
        code = int(seed in failing)
        text = f"details of {seed}\n{code} failed in 1s\n"
        return subprocess.CompletedProcess([], code, text)

    return run


def test_a_failure_is_red_and_can_be_replayed(
    summary: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    seed = 100 * nightly.SEEDS + 3
    assert nightly.main([], _suite(seed)) == 1
    output = capsys.readouterr().out
    command = f"TAFLOW_DIFFERENTIAL_SEED={seed} uv run pytest -q"
    for text in (output, summary.read_text("utf-8")):
        assert f"git switch --detach {COMMIT}\n{command}" in text
        assert f"1 of {nightly.SEEDS} seeds failed" in text
    assert f"details of {seed}" in output
    assert f"details of {seed + 1}" not in output
    # Known before the first test, for a job that runs out of time.
    assert output.startswith(f"Seeds: {seed - 3} ")


def test_a_run_without_a_failure_is_green(summary: Path) -> None:
    assert nightly.main([], _suite()) == 0
    text = summary.read_text("utf-8")
    assert f"0 of {nightly.SEEDS} seeds failed" in text
    assert text.count("passed") == nightly.SEEDS
    assert COMMIT in text


def test_the_seed_reaches_the_suite(monkeypatch: pytest.MonkeyPatch) -> None:
    ran = []

    def run(command: list[str], **options: object) -> None:
        ran.append((command, options))

    monkeypatch.setattr(nightly.subprocess, "run", run)
    nightly.run_suite(7)
    ((command, options),) = ran
    assert command[0] == sys.executable
    assert command[-1] == str(Path(nightly.__file__).parent)
    assert options["env"][nightly.VARIABLE] == "7"
