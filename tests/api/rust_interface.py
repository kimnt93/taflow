"""The public Rust interface of the published crates, and its comparison.

Run this file to compare the working tree with the committed baselines. It
needs only the standard library, a pinned nightly toolchain and a pinned
`cargo public-api`.
"""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASELINES = Path(__file__).with_name("rust_api")
PACKAGES = ("taflow", "taflow-metrics")
# The format of the listing depends on both versions.
NIGHTLY = "nightly-2026-12-01"
TOOL_VERSION = "0.53.0"
# Only a nightly compiler can name these.
UNSTABLE_TRAITS = (
    "core::marker::Forget",
    "core::marker::Freeze",
    "core::marker::Move",
    "core::marker::UnsafeUnpin",
)
INSTALL = (
    f"rustup toolchain install {NIGHTLY} --profile minimal && "
    f"cargo install cargo-public-api --version {TOOL_VERSION} --locked"
)


class ToolMissing(RuntimeError):
    """The pinned toolchain or tool is not on this computer."""


def _run(*command: str, cwd: Path) -> str:
    """Run a command, return its output and let its errors through."""
    return subprocess.run(
        command, cwd=cwd, check=True, text=True, stdout=subprocess.PIPE
    ).stdout


def require_tools() -> None:
    for command, wanted in (
        (("cargo", f"+{NIGHTLY}", "--version"), "cargo "),
        (("cargo", "public-api", "--version"), TOOL_VERSION),
    ):
        try:
            found = subprocess.run(command, text=True, capture_output=True)
        except FileNotFoundError:
            raise ToolMissing(f"cargo is missing; {INSTALL}") from None
        if found.returncode or wanted not in found.stdout:
            raise ToolMissing(
                f"`{' '.join(command)}` does not give the pinned version; "
                f"install it with: {INSTALL}"
            )


def describe_crate(package: str, source: Path) -> Path:
    """Let rustdoc describe one crate of the checkout `source` as JSON."""
    target = source / "target" / "public-api"
    _run(
        *("cargo", f"+{NIGHTLY}", "rustdoc", "--quiet", "--locked", "--lib"),
        *("--package", package, "--target-dir", str(target), "--"),
        *("-Zunstable-options", "--output-format=json", "--cap-lints=allow"),
        cwd=source,
    )
    return target / "doc" / f"{package.replace('-', '_')}.json"


def list_items(description: Path) -> list[str]:
    """List the public items of a described crate, each one once.

    Blanket implementations say nothing about the crate. The names of the
    parameters are the only sign that two inputs of one type changed places.
    """
    listing = _run(
        *("cargo", "public-api", "--rustdoc-json", str(description)),
        *("--omit", "blanket-impls"),
        *("--include", "function-parameter-names"),
        cwd=ROOT,
    )
    return clean_items(listing.splitlines())


def clean_items(items: list[str]) -> list[str]:
    """Take out what follows the private fields and no user can see."""
    kept = {}
    for item in items:
        if any(f" {trait} for " in item for trait in UNSTABLE_TRAITS):
            continue
        # Without parameters (`impl<T>`) the conditions of an automatic
        # implementation name types of private fields, and always hold.
        if item.startswith("impl "):
            item = item.partition(" where ")[0]
        kept[item] = None
    return list(kept)


def public_items(package: str, source: Path = ROOT) -> list[str]:
    return list_items(describe_crate(package, source))


def compare_items(
    old: list[str], new: list[str]
) -> tuple[list[str], list[str]]:
    """Return what breaks a user of `old`, and what `new` only adds."""
    old_items, new_items = set(old), set(new)
    added = [item for item in new if item not in old_items]
    breaks = []
    for item in old:
        if item in new_items:
            continue
        name = item.partition("(")[0]
        changed = [other for other in added if other.partition("(")[0] == name]
        if "(" in item and changed:
            breaks.append(f"{item}\n    is now {changed[0]}")
            added.remove(changed[0])
        else:
            breaks.append(f"{item}\n    is gone")
    return breaks, added


def baseline(package: str) -> Path:
    return BASELINES / f"{package}.txt"


def load_items(package: str) -> list[str]:
    return baseline(package).read_text(encoding="utf-8").splitlines()


def check_package(package: str) -> tuple[list[str], list[str]]:
    """Compare one crate of the working tree with its baseline."""
    return compare_items(load_items(package), public_items(package))


def advice(package: str, additions: list[str]) -> str:
    return (
        f"{package} has {len(additions)} new public items; add them with: "
        "uv run python tests/api/regenerate.py rust"
    )


def main() -> int:
    try:
        require_tools()
    except ToolMissing as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    failed = False
    for package in PACKAGES:
        breaks, additions = check_package(package)
        failed = failed or bool(breaks)
        print(f"{package}: {len(breaks)} broken, {len(additions)} added")
        for item in breaks:
            print(f"  broken: {item}")
        for item in additions:
            print(f"  added: {item}")
        if additions and not breaks:
            prefix = "::warning::" if os.environ.get("GITHUB_ACTIONS") else ""
            print(f"{prefix}{advice(package, additions)}")
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
