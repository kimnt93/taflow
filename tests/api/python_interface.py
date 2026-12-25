"""The public Python interface as plain data, and the rules to compare it.

The data holds what a caller can write: names, kinds, parameters with their
place and default, methods. Annotations and docstrings are not part of it.
"""

from __future__ import annotations

import enum
import importlib
import inspect
import json
import pkgutil
import re
from pathlib import Path

MODULES = (
    "taflow.indicators",
    "taflow.metrics",
    "taflow.executions",
    "taflow.op",
    "taflow",
)
POSITIONAL = {
    "positional-only",
    "positional or keyword",
    "variadic positional",
}
# `__init__` is recorded as the parameters of the class. Python 3.13 adds
# `__replace__` to every dataclass, older versions do not.
IGNORED_SPECIAL_METHODS = {"__init__", "__replace__"}


def describe_default(value: object) -> str:
    """Return a text that is equal exactly when the default is the same."""
    if isinstance(value, enum.Enum):
        return f"{type(value).__qualname__}.{value.name}"
    if isinstance(value, (tuple, list)):
        items = ", ".join(describe_default(item) for item in value)
        return f"({items})" if isinstance(value, tuple) else f"[{items}]"
    if inspect.isroutine(value) or inspect.isclass(value):
        return f"<{value.__qualname__}>"
    # The address of an object is another one in every run.
    return re.sub(r" at 0x[0-9a-fA-F]+", "", repr(value))


def describe_parameters(function: object) -> list[dict]:
    """Return the parameters of a callable in the order of its signature."""
    described = []
    for parameter in inspect.signature(function).parameters.values():
        item = {"name": parameter.name, "kind": parameter.kind.description}
        if parameter.default is not parameter.empty:
            item["default"] = describe_default(parameter.default)
        described.append(item)
    return described


def describe_member(cls: type, name: str, value: object) -> dict:
    if isinstance(value, property):
        return {"kind": "property"}
    if isinstance(value, (classmethod, staticmethod)):
        return {
            "kind": type(value).__name__,
            "parameters": describe_parameters(getattr(cls, name)),
        }
    if inspect.isfunction(value):
        # The first parameter is `self`, which a caller does not write.
        return {"kind": "method", "parameters": describe_parameters(value)[1:]}
    if isinstance(value, enum.Enum):
        return {"kind": "constant", "value": repr(value.value)}
    return {"kind": "constant", "value": describe_default(value)}


def describe_class(cls: type) -> dict:
    described = {"kind": "class"}
    if issubclass(cls, enum.Enum):
        # An IntEnum is a number, a plain Enum is not.
        described["type"] = next(
            base.__name__ for base in cls.__mro__ if base.__module__ == "enum"
        )
    else:
        described["parameters"] = describe_parameters(cls)
    members = {}
    for owner in reversed(cls.__mro__):
        # What the standard library adds differs between Python versions.
        if not owner.__module__.startswith("taflow"):
            continue
        for name, value in vars(owner).items():
            special = name.startswith("__") and inspect.isfunction(value)
            if name in IGNORED_SPECIAL_METHODS:
                continue
            if special or not name.startswith("_"):
                members[name] = describe_member(cls, name, value)
    described["members"] = members
    return described


def own_names(module: object) -> list[str]:
    """Return the names that a submodule gives: `__all__`, else its own."""
    return getattr(module, "__all__", None) or [
        name
        for name, value in vars(module).items()
        if not name.startswith("_")
        and (inspect.isclass(value) or inspect.isfunction(value))
        and value.__module__ == module.__name__
    ]


def describe(value: object) -> dict:
    if inspect.ismodule(value):
        if value.__name__ in MODULES:
            return {"kind": "module"}
        members = {
            name: describe(getattr(value, name)) for name in own_names(value)
        }
        return {"kind": "module", "members": members}
    if inspect.isclass(value):
        return describe_class(value)
    if inspect.isroutine(value):
        return {"kind": "function", "parameters": describe_parameters(value)}
    return {"kind": "value", "type": type(value).__name__}


def public_names(module: object) -> set[str]:
    """Return every name that `from module import name` is meant to give."""
    names = {
        name
        for name, value in vars(module).items()
        if not name.startswith("_")
        and not (
            inspect.ismodule(value) and not value.__name__.startswith("taflow")
        )
    }
    names.update(getattr(module, "__all__", ()))
    # A submodule can be imported even when nothing has loaded it yet.
    for found in pkgutil.iter_modules(getattr(module, "__path__", ())):
        if not found.name.startswith("_"):
            importlib.import_module(f"{module.__name__}.{found.name}")
            names.add(found.name)
    return names


def describe_names(module: object) -> dict:
    """Describe the public names; mark those that `import *` does not give."""
    names = public_names(module)
    exported = getattr(
        module, "__all__", [name for name in names if name[0] != "_"]
    )
    described = {name: describe(getattr(module, name)) for name in names}
    for name in names.difference(exported):
        described[name]["exported"] = False
    return described


def dump_interface() -> dict:
    """Describe the public interface of the installed taflow."""
    return {
        name: describe_names(importlib.import_module(name)) for name in MODULES
    }


def _compare_parameters(
    path: str, old: list[dict], new: list[dict]
) -> tuple[list[str], list[str]]:
    breaks, additions = [], []
    new_by_name = {parameter["name"]: parameter for parameter in new}
    old_names = {parameter["name"] for parameter in old}

    def places(parameters: list[dict]) -> dict[str, int]:
        positional = [p["name"] for p in parameters if p["kind"] in POSITIONAL]
        return {name: place for place, name in enumerate(positional, 1)}

    old_places, new_places = places(old), places(new)
    for parameter in old:
        name = parameter["name"]
        label = f"{path}: parameter {name!r}"
        current = new_by_name.get(name)
        if current is None:
            breaks.append(f"{label} is gone")
            continue
        if current["kind"] != parameter["kind"]:
            breaks.append(
                f"{label} was {parameter['kind']}, is {current['kind']}"
            )
        elif old_places.get(name) != new_places.get(name):
            breaks.append(
                f"{label} moved from place {old_places[name]} "
                f"to {new_places[name]}"
            )
        old_default = parameter.get("default")
        new_default = current.get("default")
        if old_default == new_default:
            continue
        if old_default is None:
            additions.append(f"{label} has the new default {new_default}")
        elif new_default is None:
            breaks.append(f"{label} lost its default {old_default}")
        else:
            breaks.append(
                f"{label} had the default {old_default}, has {new_default}"
            )
    for parameter in new:
        if parameter["name"] in old_names:
            continue
        label = f"{path}: new parameter {parameter['name']!r}"
        if "default" in parameter or parameter["kind"].startswith("variadic"):
            additions.append(label)
        else:
            breaks.append(f"{label} has no default")
    return breaks, additions


def _compare_names(
    prefix: str, old: dict, new: dict
) -> tuple[list[str], list[str]]:
    breaks, additions = [], []
    for name, entry in old.items():
        path = f"{prefix}.{name}"
        if name not in new:
            breaks.append(f"{path} is gone")
            continue
        found = _compare_entry(path, entry, new[name])
        breaks += found[0]
        additions += found[1]
    additions += [f"{prefix}.{name}" for name in new if name not in old]
    return breaks, additions


def _compare_entry(
    path: str, old: dict, new: dict
) -> tuple[list[str], list[str]]:
    for key in ("kind", "type", "value"):
        if old.get(key) != new.get(key):
            return [f"{path}: {key} was {old.get(key)}, is {new.get(key)}"], []
    breaks, additions = _compare_parameters(
        path, old.get("parameters", []), new.get("parameters", [])
    )
    exported = old.get("exported", True), new.get("exported", True)
    if exported == (True, False):
        breaks.append(f"{path} is no longer in __all__")
    elif exported == (False, True):
        additions.append(f"{path} is now in __all__")
    members = _compare_names(
        path, old.get("members", {}), new.get("members", {})
    )
    return breaks + members[0], additions + members[1]


def compare_interfaces(old: dict, new: dict) -> tuple[list[str], list[str]]:
    """Return what breaks a caller of `old`, and what `new` only adds."""
    breaks, additions = [], []
    for module, names in old.items():
        found = _compare_names(module, names, new.get(module, {}))
        breaks += found[0]
        additions += found[1]
    return breaks, additions


def _render(value: object, pad: str = "\n") -> str:
    """Render one name or member per line, so that a diff can be read."""
    if (
        not isinstance(value, dict)
        or not value
        or "same_as" in value
        or (
            isinstance(value.get("kind"), str)
            and all("same_as" in m for m in value.get("members", {}).values())
        )
    ):
        return json.dumps(value)
    inner = pad + " "
    lines = [
        f"{inner}{json.dumps(key)}: {_render(item, inner)}"
        for key, item in value.items()
    ]
    return "{" + ",".join(lines) + pad + "}"


def interface_to_text(interface: dict) -> str:
    """Render an interface; a name that repeats refers to the earlier one."""
    written: dict[str, tuple[str, dict]] = {}
    folded: dict[str, dict] = {}
    for module, names in interface.items():
        folded[module] = {}
        for name, entry in sorted(names.items()):
            earlier, same = written.get(name, ("", None))
            if entry == same:
                folded[module][name] = {"same_as": earlier}
                continue
            written.setdefault(name, (module, entry))
            entry = dict(entry)
            if "members" in entry:
                members = {}
                for member, item in sorted(entry["members"].items()):
                    earlier, same = written.get(member, ("", None))
                    members[member] = (
                        {"same_as": earlier} if item == same else item
                    )
                entry["members"] = members
            folded[module][name] = entry
    return _render(folded) + "\n"


def interface_from_text(text: str) -> dict:
    interface = json.loads(text)

    def unfold(names: dict) -> None:
        for name, entry in names.items():
            if "same_as" in entry:
                names[name] = interface[entry["same_as"]][name]
            else:
                unfold(entry.get("members", {}))

    for names in interface.values():
        unfold(names)
    return interface


def load_interface(path: Path) -> dict:
    return interface_from_text(path.read_text(encoding="utf-8"))


def indicator_classes(interface: dict) -> set[str]:
    """Return the names of the indicator classes of an interface."""
    return {
        name
        for name, entry in interface["taflow.indicators"].items()
        if entry["kind"] == "class"
    }
