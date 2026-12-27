"""Canonical native-backed signed-power adapter."""

from typing import Any
import numpy as np
from .._adapter_protocol import adapter_length
from .._native import SignedPowerOperator as _Native
from .._series import as_float64_series


class SignedPower:
    """Raise the size of a value to a power and keep its sign: ``sign(x) * abs(x)**a``.

    Input: one series. ``exponent`` defaults to 2 and is the ``a``. There is no
    warm-up. Kakushadze lists the function ``signedpower(x, a)`` as ``x^a``, which loses
    the sign for an even power and has no real value for a negative ``x`` and a
    fraction; its name asks for the sign.

    ``append``, ``extend`` and ``reset`` return ``self``, ``value`` is the latest
    result or ``None``, and ``compute`` returns the history.
    `docs/DEFINITIONS.md` names the source of the definition.

    ``keep_history=N`` keeps only the newest N outputs for ``compute``; without it
    all are kept.
    """

    def __init__(
        self,
        exponent: float = 2.0,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = _Native(float(exponent), keep_history=keep_history)

    def append(self, input: float) -> "SignedPower":
        self._state.append(float(input))
        return self

    def extend(self, input: Any) -> "SignedPower":
        values = as_float64_series(input)
        self._state.extend(values)
        return self

    def compute(self) -> np.ndarray:
        return self._state.compute()

    @property
    def value(self) -> float | None:
        return self._state.value

    def reset(self) -> "SignedPower":
        self._state.reset()
        return self

    def __len__(self) -> int:
        return adapter_length(self)
