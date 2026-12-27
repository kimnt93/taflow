"""Shared lifecycle helpers for native-backed public adapters."""

from __future__ import annotations

from typing import Any


def adapter_length(adapter: Any) -> int:
    """Return the number of bars that an adapter's Rust state has processed.

    The length of ``compute()`` is another number once ``keep_history`` limits it.
    """
    return len(adapter._state)


def install_adapter_protocol(namespace: dict[str, Any], public_names: list[str]) -> None:
    """Fill lifecycle methods shared by every native-backed public adapter."""
    for name in public_names:
        cls = namespace.get(name)
        if (
            isinstance(cls, type)
            and hasattr(cls, "append")
            and hasattr(cls, "compute")
            and not hasattr(cls, "__len__")
        ):
            cls.__len__ = adapter_length
