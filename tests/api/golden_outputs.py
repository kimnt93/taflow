"""The outputs of every indicator class of 0.1.2, and their comparison.

The archive holds the inputs as well: a new numpy may draw other numbers from
the same seed, and the outputs would then differ for no reason of taflow.
"""

from __future__ import annotations

import io
import json
import platform
from pathlib import Path
from typing import NamedTuple, Optional

import numpy as np

import taflow.indicators

ARCHIVE = Path(__file__).with_name("golden_250740e.npz")
INTENDED_CHANGES = Path(__file__).with_name("intended_changes.json")
INTENDED_ARCHIVE = Path(__file__).with_name("intended_outputs.npz")
MANIFEST = "manifest"
CPUINFO = Path("/proc/cpuinfo")
# The relative and the absolute difference that is allowed; None: no bit.
Tolerance = Optional[tuple[float, float]]
# Another architecture has its own sin, exp and their like. These are the
# tolerances of scripts/verification/correctness.py.
OTHER_ARCHITECTURE = (1e-8, 1e-10)
# Rust computes these two with functions of the C library whose last bit
# differs between glibc 2.39 and 2.43. They are not in the TA-Lib set.
LAST_BIT = (2 * np.finfo(np.float64).eps, 0.0)
LIBRARY_ROUNDING = {"MathAcosh": LAST_BIT, "MathAsinh": LAST_BIT}
# Windows, macOS and musl have a C library of their own. Its sin, log10, exp
# and their like round the last digits of these classes in another way: by
# 1.2e-12 at most. The last four differ on Windows only.
OTHER_C_LIBRARY = (1e-11, 1e-11)
C_LIBRARY_CLASSES = frozenset(
    """
    HilbertDominantCycle HilbertTransformDominantCyclePeriod
    HilbertTransformDominantCyclePhase HilbertTransformPhasor
    HilbertTransformSineWave InverseFisherTransform MathAcos MathAsin MathAtan
    MathAtanh MathCbrt MathCos MathCosh MathCot MathExp MathLog10 MathLog1p
    MathSin MathSinh MathTan MathTanh MesaAdaptiveMovingAverage
    RollingLinearRegressionAngle
    GarmanKlass GarmanKlassYangZhang LogReturn YangZhang
    """.split()
)


def same_architecture() -> bool:
    """Tell whether this computer has the architecture of the baseline."""
    return platform.machine().lower() in {"x86_64", "amd64"}


def same_c_library() -> bool:
    """Tell whether this system has the C library of the baseline."""
    return platform.libc_ver()[0] == "glibc"


def tolerance_of(name: str) -> Tolerance:
    if not same_architecture():
        return OTHER_ARCHITECTURE
    if name in C_LIBRARY_CLASSES and not same_c_library():
        return OTHER_C_LIBRARY
    return LIBRARY_ROUNDING.get(name)


def load_archive(path: Path = ARCHIVE) -> tuple[dict, dict[str, np.ndarray]]:
    """Return the manifest and the arrays of the archive."""
    with np.load(path, allow_pickle=False) as archive:
        arrays = {name: archive[name] for name in archive.files}
    return json.loads(arrays.pop(MANIFEST).tobytes()), arrays


def archive_to_bytes(manifest: dict, arrays: dict[str, np.ndarray]) -> bytes:
    text = json.dumps(manifest, sort_keys=True).encode()
    buffer = io.BytesIO()
    np.savez_compressed(
        buffer, **{MANIFEST: np.frombuffer(text, np.uint8)}, **arrays
    )
    return buffer.getvalue()


def _active_zone_list(
    zones: object, high: np.ndarray, low: np.ndarray, close: np.ndarray
) -> dict[str, np.ndarray]:
    """Drive the one class that has no `extend`: zones come and go."""
    indexes, flags, sizes = [], [], []
    for bar, (top, bottom, price) in enumerate(zip(high, low, close)):
        if bar % 3 == 0:
            # Above the price, so that a later bar reaches the zone.
            indexes.append(zones.add(top + 1.0, bottom + 1.0))
        flags.append(np.atleast_1d(zones.advance(price, max_age=20)))
        sizes.append(zones.size)
    return {
        "indexes": np.asarray(indexes),
        "flags": np.concatenate(flags),
        "sizes": np.asarray(sizes),
    }


def run_class(
    name: str, parameters: dict, inputs: list[np.ndarray]
) -> tuple[str, dict[str, np.ndarray]]:
    """Run one indicator class; return the types of its result and arrays."""
    state = getattr(taflow.indicators, name)(**parameters)
    if name == "ActiveZoneList":
        return "scripted", _active_zone_list(state, *inputs)
    result = state.extend(*inputs).compute()
    if isinstance(result, dict):
        kind, items = "dict of ", result
    elif isinstance(result, tuple):
        kind, items = "tuple of ", dict(enumerate(result))
    else:
        kind, items = "", {0: result}
    types = ", ".join(type(item).__name__ for item in items.values())
    outputs = {str(key): np.asarray(item) for key, item in items.items()}
    return kind + types, outputs


def _missing_places(array: np.ndarray) -> np.ndarray:
    if array.dtype.kind == "f":
        return np.isnan(array)
    return np.zeros(array.shape, dtype=bool)


def processor_hint() -> str:
    """Name what this processor lacks, or nothing when that is not known."""
    try:
        text = CPUINFO.read_text(encoding="utf-8")
    except OSError:
        return ""
    lines = (line.partition(":") for line in text.splitlines())
    flags = next((v.split() for k, _, v in lines if k.strip() == "flags"), [])
    lacks = [flag for flag in ("avx2", "fma") if flag not in flags]
    if not flags or not lacks:
        return ""
    return (
        f"; this is a processor without {' and '.join(lacks)}, where the C "
        "library rounds some functions differently: see README.md"
    )


def compare_array(
    old: np.ndarray, new: np.ndarray, tolerance: Tolerance
) -> str | None:
    """Return how two arrays differ, or None.

    The sign and payload of a NaN are left out: no caller sees them and the
    compiler gives no promise about them.
    """
    if old.dtype != new.dtype:
        return f"dtype was {old.dtype}, is {new.dtype}"
    if old.shape != new.shape:
        return f"shape was {old.shape}, is {new.shape}"
    missing = _missing_places(old)
    moved = missing != _missing_places(new)
    if moved.any():
        return f"NaN places differ, first at {int(np.argmax(moved))}"
    if tolerance and old.dtype.kind == "f":
        rtol, atol = tolerance
        differs = ~np.isclose(new, old, rtol, atol, equal_nan=True)
    else:
        # `!=` alone would take -0.0 for 0.0.
        differs = (old != new) | (np.signbit(old) != np.signbit(new))
        differs &= ~missing
    if not differs.any():
        return None
    place = int(np.argmax(differs))
    return (
        f"{int(differs.sum())} of {old.size} values differ, first at "
        f"{place}: {old.flat[place]!r} became {new.flat[place]!r}"
        f"{processor_hint()}"
    )


def compare_outputs(
    old: dict[str, np.ndarray],
    new: dict[str, np.ndarray],
    tolerance: Tolerance,
) -> list[str]:
    """Return how the outputs of one class differ."""
    if list(old) != list(new):
        return [f"outputs were {list(old)}, are {list(new)}"]
    found = []
    for key in old:
        difference = compare_array(old[key], new[key], tolerance)
        if difference:
            found.append(f"output {key}: {difference}")
    return found


def run_case(
    name: str, case: dict, arrays: dict[str, np.ndarray]
) -> tuple[str, dict[str, np.ndarray]]:
    """Run one class with the parameters and inputs of its archived case."""
    inputs = [arrays[f"input/{key}"] for key in case["inputs"]]
    return run_class(name, case["parameters"], inputs)


def check_class(
    name: str, manifest: dict, arrays: dict[str, np.ndarray]
) -> list[str]:
    """Run one class of an archive on this build and compare it."""
    case = manifest["classes"][name]
    returns, outputs = run_case(name, case, arrays)
    if returns != case["returns"]:
        return [f"compute() returned {case['returns']}, returns {returns}"]
    old = {key: arrays[f"output/{name}/{key}"] for key in case["outputs"]}
    return compare_outputs(old, outputs, tolerance_of(name))


class Intended(NamedTuple):
    """The classes that changed on purpose since 0.1.2.

    `manifest` and `arrays` hold their outputs after the change, in the form
    of the archive of 0.1.2, and with each class the issue it was stored for.
    """

    issues: dict[str, str]
    manifest: dict
    arrays: dict[str, np.ndarray]


def load_intended() -> Intended:
    issues = json.loads(INTENDED_CHANGES.read_text(encoding="utf-8"))
    if not INTENDED_ARCHIVE.exists():
        return Intended(issues, {"classes": {}}, {})
    return Intended(issues, *load_archive(INTENDED_ARCHIVE))


def judge(
    name: str,
    manifest: dict,
    arrays: dict[str, np.ndarray],
    intended: Intended,
) -> str | None:
    """Return why this class of the archive fails on this build, or None.

    A class that changed on purpose must still differ from 0.1.2, and must
    give the outputs that were stored for its issue.
    """
    differences = check_class(name, manifest, arrays)
    issue = intended.issues.get(name)
    if issue is None:
        return "\n".join(differences) or None
    if not differences:
        return f"listed for {issue}, but its outputs no longer differ"
    stored = intended.manifest["classes"].get(name)
    if stored is None or stored["issue"] != issue:
        return (
            f"its outputs for {issue} are not stored; add them with: "
            "uv run python tests/api/regenerate.py golden"
        )
    later = check_class(name, intended.manifest, arrays | intended.arrays)
    if not later:
        return None
    return "\n".join([f"changed again since {issue}:", *later])
