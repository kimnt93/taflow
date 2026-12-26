"""Bounded active-zone storage used by causal zone indicators."""

from numpy.typing import NDArray

from .._native import ActiveZoneListOperator as _Native
from .._transition import warn_of_change


class ActiveZoneList:
    """Bounded zone storage with causal invalidation and fluent reset."""

    def __init__(self, capacity: int = 64) -> None:
        """Create a list retaining at most ``capacity`` zones."""
        self._state = _Native(capacity)

    def add(self, top: float, bottom: float, flags: int = 0) -> int:
        """Store a normalized zone and return its native index."""
        return self._state.add(float(top), float(bottom), int(flags))

    def advance(self, price: float, max_age: int | None = None) -> NDArray:
        """Advance one bar and return as many flags as zones are left.

        A flag does not tell its zone, and those of the last zones are missing.
        Use :meth:`advance_flags`: this method gives its result from taflow 1.0,
        and until then a ``FutureWarning``.
        """
        warn_of_change(
            "ActiveZoneList.advance returns only as many flags as zones are left; "
            "from taflow 1.0 it returns one for each zone that was active before the "
            "step. Call advance_flags() for the new result."
        )
        return self._state.advance(float(price), max_age)

    def advance_flags(self, price: float, max_age: int | None = None) -> NDArray:
        """Advance one bar and return a flag for each zone active before it.

        The flags are in the order in which the zones were added. True: the price
        is in the zone, its edges included, and the zone leaves the list. A zone
        that leaves because it is more than ``max_age`` bars old has False, because
        the price did not take it. The list is then as after :meth:`advance`.

        Parameters
        ----------
        price : float
            Price of the bar. NaN is in no zone.
        max_age : int, optional
            Bars after which a zone leaves the list. ``None`` keeps it.
        """
        return self._state.advance_flags(float(price), max_age)

    @property
    def size(self) -> int:
        """Return the number of active zones."""
        return self._state.size

    def reset(self) -> "ActiveZoneList":
        """Clear all zones and return this adapter."""
        self._state.reset()
        return self

    def __len__(self) -> int:
        """Return the number of active zones."""
        return self.size
