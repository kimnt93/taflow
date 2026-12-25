"""Add the new public names of the current build to the baselines.

    uv run python tests/api/regenerate.py [python] [golden] [rust]

An old entry is never dropped or changed: when the current build breaks one,
this program names it and writes nothing. README.md in this directory tells
how the baselines were made from 0.1.2.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import golden_outputs
import golden_series
import python_interface
import rust_interface

import taflow.indicators

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PYTHON_API = HERE / "python_api.json"


class Refused(RuntimeError):
    """The baselines stay as they are."""


def refuse(breaks: list[str]) -> None:
    if breaks:
        raise Refused("\n".join(breaks))


def updated_interface(old: dict, new: dict) -> dict:
    """Return `new` when it keeps all of `old`, else refuse."""
    refuse(python_interface.compare_interfaces(old, new)[0])
    return new


def updated_items(
    old: list[str], new: list[str], paths: dict[str, str]
) -> list[str]:
    """Return `new` when it keeps all of `old`, else refuse."""
    refuse(rust_interface.compare_items(old, new, paths)[0])
    return new


def talib_classes() -> set[str]:
    """Return the classes that the registry compares with TA-Lib."""
    sys.path.insert(0, str(ROOT))
    from scripts.verification.registry import build_registry

    return {
        spec.cls.__name__
        for spec in build_registry().values()
        if spec.cls and spec.talib_name
    }


def updated_intended(
    manifest: dict, arrays: dict, intended: golden_outputs.Intended
) -> golden_outputs.Intended:
    """Store the outputs of each listed class once for its issue.

    `updated_archive` refuses a class that changed again under the same issue.
    """
    classes, outputs = {}, {}
    for name, issue in intended.issues.items():
        if name not in manifest["classes"]:
            raise Refused(f"{name}: intended to change, but not in 0.1.2")
        case = intended.manifest["classes"].get(name)
        found = intended.arrays
        if case is None or case["issue"] != issue:
            case = manifest["classes"][name]
            returns, new = golden_outputs.run_case(name, case, arrays)
            case = {
                **case,
                "returns": returns,
                "outputs": list(new),
                "issue": issue,
            }
            found = {f"output/{name}/{key}": new[key] for key in new}
        classes[name] = case
        for key in case["outputs"]:
            outputs[f"output/{name}/{key}"] = found[f"output/{name}/{key}"]
    return golden_outputs.Intended(
        intended.issues, {"classes": classes}, outputs
    )


def updated_archive(
    manifest: dict,
    arrays: dict,
    names: set[str],
    intended: golden_outputs.Intended,
) -> tuple[dict, dict]:
    """Return the archive with those of the classes `names` that it lacks."""
    breaks = []
    for name in manifest["classes"]:
        reason = golden_outputs.judge(name, manifest, arrays, intended)
        if reason:
            breaks.append(f"{name}: {reason}")
    refuse(breaks)

    # The series of the archive come first: numpy may draw others today.
    drawn = golden_series.make_series()
    arrays = {f"input/{key}": item for key, item in drawn.items()} | arrays
    classes = dict(manifest["classes"])
    added = sorted(names - set(classes))
    for name in added:
        inputs = golden_series.series_names(getattr(taflow.indicators, name))
        unknown = [key for key in inputs if f"input/{key}" not in arrays]
        if unknown:
            raise Refused(
                f"{name}: golden_series.py has no series for {unknown}; "
                "add it to `make_series` or to `ARGUMENTS`"
            )
        parameters = golden_series.PARAMETERS.get(name, {})
        returns, outputs = golden_outputs.run_class(
            name, parameters, [arrays[f"input/{key}"] for key in inputs]
        )
        for key, values in outputs.items():
            arrays[f"output/{name}/{key}"] = values
        classes[name] = {
            "parameters": parameters,
            "inputs": inputs,
            "returns": returns,
            "outputs": list(outputs),
        }
    talib = {*manifest["talib"], *(talib_classes() & set(added))}
    return {"classes": classes, "talib": sorted(talib)}, arrays


def python_part(create: bool, source: Path) -> dict[Path, bytes]:
    old = {}
    if may_read(PYTHON_API, create):
        old = python_interface.load_interface(PYTHON_API)
    new = updated_interface(old, python_interface.dump_interface())
    return {PYTHON_API: python_interface.interface_to_text(new).encode()}


def golden_part(create: bool, source: Path) -> dict[Path, bytes]:
    old = {"classes": {}, "talib": []}, {}
    if may_read(golden_outputs.ARCHIVE, create):
        old = golden_outputs.load_archive()
    names = python_interface.indicator_classes(
        python_interface.dump_interface()
    )
    before = golden_outputs.load_intended()
    intended = updated_intended(*old, before)
    new = updated_archive(*old, names, intended)
    files = {golden_outputs.ARCHIVE: golden_outputs.archive_to_bytes(*new)}
    if intended.issues or before.manifest["classes"]:
        files[golden_outputs.INTENDED_ARCHIVE] = (
            golden_outputs.archive_to_bytes(intended.manifest, intended.arrays)
        )
    return files


def rust_part(create: bool, source: Path) -> dict[Path, bytes]:
    rust_interface.require_tools()
    files = {}
    for package in rust_interface.PACKAGES:
        path = rust_interface.baseline(package)
        old = []
        if may_read(path, create):
            old = rust_interface.load_items(package)
        new = updated_items(old, *rust_interface.public_items(package, source))
        files[path] = ("\n".join(new) + "\n").encode()
    return files


def may_read(path: Path, create: bool) -> bool:
    """Tell whether a baseline exists; only `--create` may do without."""
    if not path.exists() and not create:
        raise Refused(f"{path.name} is missing; get it back from git")
    return path.exists()


PARTS = {"python": python_part, "golden": golden_part, "rust": rust_part}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "parts", nargs="*", help=f"{', '.join(PARTS)}; default: all of them"
    )
    parser.add_argument(
        "--create",
        action="store_true",
        help="make the baselines that do not exist yet",
    )
    parser.add_argument(
        "--source",
        type=Path,
        default=ROOT,
        help="the checkout whose Rust crates are listed",
    )
    arguments = parser.parse_args()
    unknown = [part for part in arguments.parts if part not in PARTS]
    if unknown:
        parser.error(f"unknown part: {', '.join(unknown)}")
    files: dict[Path, bytes] = {}
    try:
        for part in arguments.parts or PARTS:
            files |= PARTS[part](arguments.create, arguments.source.resolve())
    except (Refused, rust_interface.ToolMissing) as error:
        print(f"refused, nothing was written:\n{error}", file=sys.stderr)
        return 1
    for path, content in files.items():
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(content)
    return 0


if __name__ == "__main__":
    sys.exit(main())
