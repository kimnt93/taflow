"""The public Rust interface of the published crates, and its comparison.

Run this file to compare the working tree with the committed baselines. It
needs only the standard library, a pinned nightly toolchain and a pinned
`cargo public-api`.
"""

from __future__ import annotations

import json
import os
import re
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
TYPES = {"struct", "enum", "union", "trait", "type_alias"}
RUST_PATH = re.compile(r"\b[a-z_]\w*(?:::\w+)+")
DECLARATION = re.compile(
    r"\bpub (?:struct|enum|union|trait|type) (\w+(?:::\w+)+)"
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


def public_paths(description: Path) -> dict[str, str]:
    """Map every public path of a type or trait to one path of that item.

    The numbers that rustdoc gives to items decide what is one item, so two
    types that only share a name stay two. A `pub use ...::*` is not followed:
    a path that exists only through it is compared by its spelling.
    """
    crate = json.loads(description.read_text(encoding="utf-8"))
    index = crate["index"]
    found: dict[int, list[str]] = {}

    def visit(module: int, path: str, parents: tuple[int, ...]) -> None:
        for number in index[str(module)]["inner"]["module"]["items"]:
            item = index.get(str(number))
            name = item and (item["name"] or item["inner"]["use"]["name"])
            while item and "use" in item["inner"]:
                use = item["inner"]["use"]
                number = None if use["is_glob"] else use["id"]
                item = index.get(str(number))
            kind = next(iter(item["inner"])) if item else None
            if kind == "module" and number not in parents:
                visit(number, f"{path}::{name}", (*parents, number))
            elif kind in TYPES:
                found.setdefault(number, []).append(f"{path}::{name}")

    root = crate["root"]
    visit(root, index[str(root)]["name"], (root,))
    first = {
        number: min(paths, key=lambda path: (path.count("::"), path))
        for number, paths in found.items()
    }
    return {p: first[number] for number in found for p in found[number]}


def respell(item: str, paths: dict[str, str]) -> str:
    """Write every type of a listed item by the one path chosen for it."""

    def chosen(match: re.Match) -> str:
        parts = match[0].split("::")
        for end in range(len(parts), 1, -1):
            path = paths.get("::".join(parts[:end]))
            if path:
                return "::".join([path, *parts[end:]])
        return match[0]

    return RUST_PATH.sub(chosen, item)


def public_items(
    package: str, source: Path = ROOT
) -> tuple[list[str], dict[str, str]]:
    """Return the listing of a crate and its public paths.

    The tool lists the methods of a type at one of its paths only. The lines
    `pub use A as B` that follow say which other paths lead to the same type.
    """
    description = describe_crate(package, source)
    paths = public_paths(description)
    others = [
        f"pub use {chosen} as {path}"
        for path, chosen in sorted(paths.items())
        if path != chosen
    ]
    return list_items(description) + others, paths


def compare_items(
    old: list[str], new: list[str], paths: dict[str, str]
) -> tuple[list[str], list[str]]:
    """Return what breaks a user of `old`, and what `new` only adds.

    `paths` are the public paths of `new`: the tool may name a type by another
    of its paths than before. That is no change while the old path leads there.
    """
    known = {respell(item, paths) for item in old}
    current = {respell(item, paths) for item in new}
    declared = {match[1] for match in map(DECLARATION.search, old) if match}

    def is_new_path(item: str) -> bool:
        match = DECLARATION.search(item)
        return bool(match and match[1] in paths and match[1] not in declared)

    # A new path of a type has its own declaration beside the `pub use` line.
    added = [
        item
        for item in new
        if not item.startswith("pub use ")
        and (respell(item, paths) not in known or is_new_path(item))
    ]
    breaks = []
    for item in old:
        spelled = respell(item, paths)
        if spelled in current:
            continue
        name = spelled.partition("(")[0]
        changed = [
            other
            for other in added
            if respell(other, paths).partition("(")[0] == name
        ]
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
    return compare_items(load_items(package), *public_items(package))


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
