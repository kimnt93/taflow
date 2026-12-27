"""Shared native boundary for two-output unary rolling states."""

from ._unary_state import UnaryStateAdapter


class RollingPairState(UnaryStateAdapter):
    def __init__(
        self,
        timeperiod: int = 30,
        *,
        keep_history: int | None = None,
    ) -> None:
        self._state = self._native_cls(timeperiod, keep_history=keep_history)
