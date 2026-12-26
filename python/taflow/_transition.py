"""Warnings for a definition whose default changes in taflow 1.0."""

from __future__ import annotations

import os
import sys
import warnings

# As the frames name it: `__file__` can differ by a `..`, or name another folder when
# the package has only compiled files.
_PACKAGE = os.path.dirname(sys._getframe().f_code.co_filename) + os.sep


class _NotGiven:
    """The default of a keyword for which ``None`` is a choice of its own."""

    def __repr__(self) -> str:
        return "<not given>"


NOT_GIVEN = _NotGiven()


def warn_of_change(message: str) -> None:
    """Give a ``FutureWarning`` at the line outside the package that led here."""
    level = 2
    frame = sys._getframe(1)
    while frame.f_back and frame.f_code.co_filename.startswith(_PACKAGE):
        frame = frame.f_back
        level += 1
    warnings.warn(message, FutureWarning, stacklevel=level)


def choose(
    name: str, value: str | None, change: str, *, new: str, kept: str
) -> str:
    """Return the value of a keyword that selects a definition.

    Without a value it is ``kept``, the definition of today, with a warning that
    starts with ``change`` and names both values.
    """
    if value is None:
        warn_of_change(
            f"{change} Pass {name}={new!r} for the new result or "
            f"{name}={kept!r} to keep this one."
        )
        return kept
    if value not in (new, kept):
        raise ValueError(f"{name} must be {new!r} or {kept!r}, not {value!r}")
    return value
