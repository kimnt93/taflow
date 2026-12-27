"""Run the suite with new seeds, and say how to replay one that fails.

    python tests/differential/nightly.py               # seeds of this workflow run
    python tests/differential/nightly.py --seed 7      # this one alone

`.github/workflows/nightly.yml` calls it. The seeds come from the number of the
run, so a run that is repeated has the same ones.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
VARIABLE = "TAFLOW_DIFFERENTIAL_SEED"
SEEDS = 12
# A runner of GitHub has four processors, and one seed uses one of them.
SIDE_BY_SIDE = 4
Result = subprocess.CompletedProcess


def choose_seeds(run: str, given: str = "") -> list[int]:
    """Return the given seed alone, or the seeds of a workflow run."""
    text = given or run
    if not (text.isascii() and text.isdigit() and len(text) <= 18):
        raise ValueError(f"{text!r} is no seed: it takes 1 to 18 digits")
    first = int(text)
    return [first] if given else [first * SEEDS + n for n in range(SEEDS)]


def run_suite(seed: int) -> Result[str]:
    """Run every differential test with one seed."""
    command = [sys.executable, "-m", "pytest", "-q", "--tb=short"]
    options = ["-W", "ignore", "-p", "no:cacheprovider", str(HERE)]
    return subprocess.run(
        [*command, *options],
        cwd=ROOT,
        env=os.environ | {VARIABLE: str(seed)},
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )


def replay(seed: int, commit: str) -> str:
    """Return the commands that repeat a seed in a clone of the repository."""
    return (
        f"git fetch origin {commit}\n"
        f"git switch --detach {commit}\n"
        f"{VARIABLE}={seed} uv run pytest -q tests/differential"
    )


def report(results: dict[int, Result[str]], commit: str) -> str:
    """Return the summary of a run as Markdown."""
    failed = [seed for seed, result in results.items() if result.returncode]
    lines = [
        f"## {len(failed)} of {len(results)} seeds failed",
        "",
        f"Commit `{commit}`",
        "",
        "| Seed | Result |",
        "|---|---|",
    ]
    for seed, result in results.items():
        last = result.stdout.strip().rpartition("\n")[2]
        state = "failed" if result.returncode else "passed"
        lines.append(f"| `{seed}` | {state}: {last} |")
    for seed in failed:
        lines += ["", f"Replay seed {seed}:", "", "```bash"]
        lines += [replay(seed, commit), "```"]
    return "\n".join(lines) + "\n"


def main(
    arguments: list[str] | None = None,
    suite: Callable[[int], Result[str]] = run_suite,
) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--seed", default="", help="run only this one")
    options = parser.parse_args(arguments)
    commit = os.environ["GITHUB_SHA"]
    seeds = choose_seeds(os.environ["GITHUB_RUN_ID"], options.seed)
    # Now, so that they are known when the time of the job runs out.
    print("Seeds:", *seeds, flush=True)
    with ThreadPoolExecutor(SIDE_BY_SIDE) as pool:
        results = dict(zip(seeds, pool.map(suite, seeds)))
    for seed, result in results.items():
        if result.returncode:
            print(f"::group::Seed {seed} failed")
            print(result.stdout, "::endgroup::", sep="\n")
            print(f"::error::Seed {seed} failed at {commit}. Replay it with:")
            print(replay(seed, commit))
    text = report(results, commit)
    with open(
        os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8"
    ) as file:
        file.write(text)
    print(text)
    return int(any(result.returncode for result in results.values()))


if __name__ == "__main__":
    sys.exit(main())
