"""Causal execution graph, expression engine, and column adapters.

The graph executes each input row once.  Indicator nodes own persistent
state, while expression nodes read already-computed values from the current
row.  A node has one place in the order of a bar, so a shared sub-expression is
evaluated once even when several outputs depend on it.
"""

from __future__ import annotations

from dataclasses import dataclass
from functools import cached_property
from inspect import signature
from operator import index as as_int
from typing import Any, Callable, Iterator, Mapping, Sequence

import numpy as np

from ._series import as_float64_series, one_column
from ._timestamps import NO_TIME, dates_as_float64, in_nanoseconds
from .session import _whole_numbers

# float64 holds each integer below this one, and not each above it.
_ROUNDED_FROM = 2.0**53


class Expr:
    """A lazy scalar expression evaluated against one input bar.

    Parameters
    ----------
    fn : callable
        Function receiving a mapping of source names to scalar values.
    deps : iterable of Expr, optional
        Expressions that must be evaluated before this expression.
    name : str, optional
        Human-readable expression name used in graph diagnostics.
    """

    # The length of the tuple that the node gives, 0 for one number, None when
    # only a bar can tell.
    _width: int | None = None

    # A number of an expression, which reads no field, unlike a function of a user.
    _is_constant = False

    # Without this, `__getitem__` would make a node an endless iterator.
    __iter__ = None

    def __init__(
        self,
        fn: Callable[[Mapping[str, float]], float],
        deps: object = (),
        name: object = "expr",
    ) -> None:
        """Initialize this adapter and process the supplied input series.

        Parameters
        ----------
        fn : object
            Input parameter or configuration value for this operation.
        deps : object
            Input parameter or configuration value for this operation.
        name : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self._fn, self.deps, self.name = fn, tuple(deps), name

    def eval(self, row: Mapping[str, float]) -> float:
        """Evaluate the expression for one aligned input row.

        Parameters
        ----------
        row : Mapping[str, float]
            Values for all source fields referenced by this expression.

        Returns
        -------
        float
            The scalar expression result.
        """
        return self._fn(row)

    def _binary(self, other: object, op: object, symbol: object) -> object:
        """Execute the _binary operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.
        op : object
            Input parameter or configuration value for this operation.
        symbol : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        if isinstance(other, Expr):
            rhs = other
        else:
            rhs = Expr(lambda _row: other, name=repr(other))
            rhs._is_constant = True
        result = Expr(
            lambda row: op(self.eval(row), rhs.eval(row)),
            (self, rhs),
            f"({self.name}{symbol}{rhs.name})",
        )
        # Keep the operation explicit: a bar runs it on the values of its
        # operands instead of asking them again through the closure.
        result._operation = (op, self, rhs)
        return result

    def __add__(self, other: object) -> object:
        """Execute the __add__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: a + b, "+")

    def __radd__(self, other: object) -> object:
        """Execute the __radd__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: b + a, "+")

    def __sub__(self, other: object) -> object:
        """Execute the __sub__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: a - b, "-")

    def __rsub__(self, other: object) -> object:
        """Execute the __rsub__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: b - a, "-")

    def __mul__(self, other: object) -> object:
        """Execute the __mul__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: a * b, "*")

    def __rmul__(self, other: object) -> object:
        """Execute the __rmul__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: b * a, "*")

    def __truediv__(self, other: object) -> object:
        """Execute the __truediv__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: a / b if b else np.nan, "/")

    def __rtruediv__(self, other: object) -> object:
        """Execute the __rtruediv__ operation through the native Rust implementation.

        Parameters
        ----------
        other : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return self._binary(other, lambda a, b: b / a if a else np.nan, "/")

    def __neg__(self) -> object:
        """Execute the __neg__ operation through the native Rust implementation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        result = Expr(lambda row: -self.eval(row), (self,), f"(-{self.name})")
        result._operation = (lambda value: -value, self)
        return result

    def __getitem__(self, index: int) -> Expr:
        """Pick one output of a node that gives a tuple, such as Bollinger Bands.

        Parameters
        ----------
        index : int
            Place of the output in the tuple; a negative one counts from the end.

        Returns
        -------
        Expr
            Node of that output, NaN while the tuple node has no result. The
            tuple node steps once for each bar, whatever number of picks it has.

        Raises
        ------
        TypeError
            ``index`` is no int, or the node gives one number.
        IndexError
            The tuple has no such output. For an indicator of TAFlow both are
            known here; for any other node the first tuple of a bar tells.
        """
        try:
            index = as_int(index)
        except TypeError:
            kind = type(index).__name__
            raise TypeError(f"node[i] needs an int, not {kind}") from None
        name, width = self.name, self._width

        def pick(value: object) -> object:
            if isinstance(value, (tuple, list)):
                if not -len(value) <= index < len(value):
                    raise IndexError(
                        f"node {name!r} has {len(value)} outputs, none is [{index}]"
                    )
                return np.nan if value[index] is None else value[index]
            if _is_nan(value):
                return np.nan
            kind = type(value).__name__
            raise TypeError(f"node[i] needs a tuple, node {name!r} gave {kind}")

        if width == 0:
            raise TypeError(f"node {name!r} gives one number, use it without [{index}]")
        if width:
            pick((None,) * width)  # Refuses an index that no bar can have.
        result = Expr(lambda row: pick(self.eval(row)), (self,), f"{name}[{index}]")
        result._operation = (pick, self)
        return result


def _is_nan(value: object) -> bool:
    """Tell whether a value of any type is NaN, the one value unequal to itself."""
    try:
        return bool(value != value)
    except Exception:  # An array of several numbers, pandas.NA: no NaN.
        return False


@dataclass(frozen=True)
class _Source(Expr):
    field: str = ""
    _width = 0

    def __init__(self, field: str) -> None:
        """Initialize this adapter and process the supplied input series.

        Parameters
        ----------
        field : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        object.__setattr__(self, "field", field)
        object.__setattr__(self, "name", field)
        object.__setattr__(self, "deps", ())
        object.__setattr__(self, "_fn", lambda row: row[field])


class _Indicator(Expr):
    def __init__(
        self, name: str, state: Any, inputs: Sequence[Expr], skip_nan: bool = False
    ) -> None:
        """Initialize this adapter and process the supplied input series.

        Parameters
        ----------
        name : object
            Input parameter or configuration value for this operation.
        state : object
            Input parameter or configuration value for this operation.
        inputs : object
            Input parameter or configuration value for this operation.
        skip_nan : bool
            Whether a bar with a NaN input leaves the state alone.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self.state, self.inputs = state, tuple(inputs)
        self.skip_nan = skip_nan
        super().__init__(lambda row: self._value, self.inputs, name)
        self._value = np.nan

    @cached_property
    def _width(self) -> int | None:
        """Ask a state of TAFlow for its outputs; one of a user may not know."""
        if not type(self.state).__module__.startswith("taflow.indicators."):
            return None
        # Also without a bar the history has an array, or a column, per output.
        history = self.state.compute()
        if isinstance(history, tuple):
            return len(history)
        return history.shape[1] if history.ndim > 1 else 0

    @cached_property
    def _timestamp(self) -> int | None:
        """The place of the input that is a time for a class of TAFlow, if any."""
        for cls in type(self.state).__mro__:
            if cls.__module__.startswith("taflow.indicators."):
                names = list(signature(cls.append).parameters)[1:]
                return names.index("timestamp") if "timestamp" in names else None
        return None

    def step(self, *values: object) -> object:
        """Feed one bar to the state and return its result.

        Parameters
        ----------
        *values : object
            The values of the inputs on this bar, in their order.

        Returns
        -------
        object
            The number or the tuple of the state; NaN without a result, and for
            a bar that ``skip_nan`` keeps away from the state.
        """
        if self.skip_nan and any(map(_is_nan, values)):
            self._value = np.nan
            return np.nan
        value = self.state.append(*values)
        # Canonical Python adapters use fluent ``append`` and expose the
        # latest scalar through ``value``; native states may return it
        # directly. Normalize both forms for graph execution.
        if value is self.state:
            value = getattr(self.state, "value", None)
        if value is None:
            value = np.nan
        self._value = value
        return value

    def reset(self) -> object:
        """Execute the reset operation through the native Rust implementation.

        Returns
        -------
        Self
            The updated adapter, native value, aligned output array, or execution node.
        """
        if hasattr(self.state, "reset"):
            self.state.reset()
        self._value = np.nan


class _Expression(Expr):
    def __init__(self, expression: Expr) -> None:
        """Initialize this adapter and process the supplied input series.

        Parameters
        ----------
        expression : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self.expression = expression
        self._width = expression._width
        super().__init__(expression._fn, expression.deps, expression.name)


def _plan(outputs: Mapping[str, Expr]) -> tuple:
    """Put the nodes below the outputs in the order in which a bar runs them.

    A bar is a list of values: one for each field, then one for each step. A
    step is a function and the places of its operands, or None for a function
    of a user, which takes the row. A node has one step, however many nodes use
    it. The walk does not recurse: a chain may be longer than that allows.

    Parameters
    ----------
    outputs : mapping[str, Expr]
        The node of each output name.

    Returns
    -------
    tuple
        The outputs, the fields that they need, the steps, and the place of
        the value of each output.
    """
    order, seen = [], set()
    waiting = [(node, False) for node in reversed(outputs.values())]
    while waiting:
        node, has_operands = waiting.pop()
        if has_operands:
            order.append(node)
        elif id(node) not in seen:
            seen.add(id(node))
            waiting.append((node, True))
            waiting.extend((below, False) for below in reversed(_operands(node)))

    fields, places, steps = {}, {}, []
    for node in order:
        if isinstance(node, _Source):
            fields.setdefault(node.field, len(fields))
    for node in order:
        if isinstance(node, _Source):
            places[id(node)] = fields[node.field]
        elif isinstance(node, _Expression):
            places[id(node)] = places[id(node.expression)]
        else:
            places[id(node)] = len(fields) + len(steps)
            operands = tuple(places[id(below)] for below in _operands(node))
            if isinstance(node, _Indicator):
                steps.append((node.step, operands))
            elif hasattr(node, "_operation"):
                steps.append((node._operation[0], operands))
            else:
                steps.append((node.eval, None))
    ends = {name: places[id(node)] for name, node in outputs.items()}
    return outputs, tuple(fields), tuple(steps), ends


def _operands(node: Expr) -> tuple[Expr, ...]:
    """Return the nodes whose values a node needs."""
    return (node.expression,) if isinstance(node, _Expression) else node.deps


def _raw_tuple(name: str, width: int) -> ValueError:
    """Return the error for an output that does not fit in one column."""
    return ValueError(
        f"output {name!r} gives {width} numbers for each bar, extend needs one: "
        "pick it with node[i], such as node[0]"
    )


def _column(values: Any) -> np.ndarray | list[int | float]:
    """Return a column of `extend`: float64, unless that could mix up two integers.

    A column of integers or of dates with one from 2**53 on is a list. It holds
    Python integers if float64 rounds any of them. All of them, as numpy rounds an
    integer to compare it with a float64. Otherwise it holds the same floats, but
    those of Python: these compare exactly with the integers of another call.
    """
    column = as_float64_series(values)
    if getattr(getattr(values, "dtype", None), "kind", None) == "f":
        return column
    if not (np.abs(column) >= _ROUNDED_FROM).any():
        return column
    if hasattr(values, "columns"):  # It has one, or it was refused above.
        values = values[next(iter(values.columns))]
    whole = _whole_numbers(values)
    if whole is None:
        return column
    floats, integers = column.tolist(), whole.tolist()
    for bar in np.flatnonzero(np.isnan(column)):
        integers[bar] = np.nan
    # Python compares the two exactly. A missing one is not equal to itself.
    is_rounded = any(a != b and a == a for a, b in zip(floats, integers))
    return integers if is_rounded else floats


def _times(plan: tuple, rows: Mapping[str, Any]) -> tuple[tuple, dict[str, list]]:
    """Give nanoseconds to the nodes that read a column of dates as a timestamp.

    Parameters
    ----------
    plan : tuple
        What `_plan` returned.
    rows : mapping[str, sequence]
        The columns of `extend`.

    Returns
    -------
    tuple
        The plan for these columns, and the columns of nanoseconds that nothing but
        timestamps reads. A column with another reader stays as it is, and the steps
        of the plan put the nanoseconds in the place of its counts.
    """
    outputs, fields, steps, ends = plan
    timestamps: dict[int, list[tuple[int, int]]] = {}
    others = set(ends.values())
    for number, (run, operands) in enumerate(steps):
        node = getattr(run, "__self__", None)
        if operands is None:  # A function of a user can read every field.
            if not getattr(node, "_is_constant", False):
                others.update(range(len(fields)))
            continue
        at = node._timestamp if isinstance(node, _Indicator) else None
        for place, operand in enumerate(operands):
            if place == at and operand < len(fields):
                timestamps.setdefault(operand, []).append((number, place))
            else:
                others.add(operand)

    steps, columns = list(steps), {}
    for operand, readers in timestamps.items():
        field = fields[operand]
        if field not in rows:  # The first bar says so.
            continue
        skips = all(steps[number][0].__self__.skip_nan for number, _ in readers)
        times = in_nanoseconds(one_column(rows[field]), missing_ok=skips)
        if times is None:
            continue
        times = times.tolist() if isinstance(times, np.ndarray) else times
        times = [np.nan if one is None or one == NO_TIME else one for one in times]
        if operand not in others:
            columns[field] = times
            continue
        for number, place in readers:
            run, operands = steps[number]
            steps[number] = (_with_times(run, place, iter(times)), operands)
    return (outputs, fields, tuple(steps), ends), columns


def _with_times(run: Callable, place: int, times: Iterator) -> Callable:
    """Return a step that takes the next time in the place of an operand."""
    return lambda *values: run(*values[:place], next(times), *values[place + 1 :])


class Pipeline:
    """A reusable one-pass causal indicator dependency graph.

    Each input row is dispatched once. Indicator state is retained between
    calls, and shared expression nodes are evaluated once per row.
    """

    def __init__(self) -> None:
        """Initialize this adapter and process the supplied input series.

        Returns
        -------
        None
            The constructor initializes the adapter and returns no value.
        """
        self._sources: dict[str, _Source] = {}
        self._nodes: list[Expr] = []
        self._outputs: dict[str, Expr] = {}
        self._plan = _plan(self._outputs)

    def source(self, field: str) -> Expr:
        """Return the memoized source node for an input field.

        Parameters
        ----------
        field : str
            Name used in rows passed to :meth:`append` or :meth:`extend`.

        Returns
        -------
        Expr
            Source expression node.
        """
        if field not in self._sources:
            self._sources[field] = _Source(field)
        return self._sources[field]

    def indicator(
        self, name: str, state: Any, *inputs: Expr, skip_nan: bool = False
    ) -> Expr:
        """Add a stateful indicator node to the graph.

        Parameters
        ----------
        name : str
            Stable diagnostic name for the node.
        state : object
            Object exposing ``append(*values)`` and optionally ``reset()``.
        *inputs : Expr
            Source or derived expressions consumed by the state object.
        skip_nan : bool, default False
            When true, a bar on which any input is NaN does not step the state,
            and the node gives NaN for it. The default feeds NaN to the state
            like any other value.

        Returns
        -------
        Expr
            The newly created indicator expression.
        """
        node = _Indicator(name, state, inputs, skip_nan)
        self._nodes.append(node)
        return node

    def expression(self, name: str, expression: Expr) -> Expr:
        """Add a derived expression node and return it.

        Parameters
        ----------
        name : str
            Stable output-node name.
        expression : Expr
            Expression evaluated from graph dependencies.

        Returns
        -------
        Expr
            The registered expression node.
        """
        node = _Expression(expression)
        self._nodes.append(node)
        return node

    def output(self, name: str, node: Expr) -> Expr:
        """Expose a graph node under an output name.

        Parameters
        ----------
        name : str
            Name used in pipeline result mappings.
        node : Expr
            Node emitted for each input bar.

        Returns
        -------
        Expr
            The same node for fluent graph construction.
        """
        # A new mapping: `append` sees by it that its plan is of other outputs.
        self._outputs = {**self._outputs, name: node}
        return node

    @property
    def outputs(self) -> tuple[str, ...]:
        """Execute the outputs operation through the native Rust implementation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        return tuple(self._outputs)

    def reset(self) -> object:
        """Reset all stateful nodes and return this pipeline.

        Returns
        -------
        Pipeline
            This pipeline after every indicator node has been reset.
        """
        for node in self._nodes:
            if isinstance(node, _Indicator):
                node.reset()
        return self

    def append(self, row: Mapping[str, float]) -> dict[str, float]:
        """Dispatch one aligned bar through the graph exactly once.

        Every field is read before the first state steps, so a bar with a
        missing field leaves the pipeline as it was.

        Parameters
        ----------
        row : mapping[str, float]
            Current values for every source field that an output needs.

        Returns
        -------
        dict[str, float]
            Current values for all named pipeline outputs; a tuple for an output
            that is a tuple node.

        Raises
        ------
        KeyError
            A field that an output needs is missing.
        """
        if self._plan[0] is not self._outputs:
            self._plan = _plan(self._outputs)
        _, fields, steps, ends = self._plan
        values = [row[field] for field in fields]
        for run, operands in steps:
            if operands is None:
                values.append(run(row))
            else:
                values.append(run(*[values[place] for place in operands]))
        return {name: values[place] for name, place in ends.items()}

    def extend(self, rows: Mapping[str, Sequence[float]]) -> dict[str, np.ndarray]:
        """Run aligned columns, bar by bar, and return same-length arrays.

        The nodes get the numbers of a column as float64. Only integers and
        datetime64 or timedelta64 that float64 would round stay exact, as
        Python integers: a date is its count in the unit of the column. So a
        node that compares session ids or times in nanoseconds sees what
        `append` with the same values shows it, and an expression of them is
        exact until its result becomes float64. Only the ``timestamp`` of an
        indicator of TAFlow, fed by the column itself, gets a date in Unix
        nanoseconds, whatever the unit of the column is.

        Parameters
        ----------
        rows : mapping[str, sequence[float]]
            Equal-length chronological source columns. A missing value is NaN,
            and a ``NaT`` the lowest number of 64 bits.

        Returns
        -------
        dict[str, numpy.ndarray]
            Same-length output columns with causal warm-up values preserved.

        Raises
        ------
        KeyError
            A column that an output needs is missing; no state has stepped.
        ValueError
            The columns differ in length, one is not numeric, or an output is a
            tuple node. The last is known before the first step for an indicator
            of TAFlow, and with the first tuple for any other node. Or a date for
            a ``timestamp`` is missing, or no whole number of nanoseconds in 64
            bits; no state has stepped.
        """
        rows = dict(rows.items())
        if self._plan[0] is not self._outputs:
            self._plan = _plan(self._outputs)
        plan = self._plan
        plan_of_times, times = _times(plan, rows)
        columns = {
            name: times[name] if name in times else _column(values)
            for name, values in rows.items()
        }
        if not columns:
            return {name: np.empty(0) for name in self._outputs}
        length = len(next(iter(columns.values())))
        if any(len(values) != length for values in columns.values()):
            raise ValueError("all pipeline inputs must have the same length")
        if length:
            for name, node in self._outputs.items():
                # An output needs `deps` and `eval`, it may be no Expr.
                if width := getattr(node, "_width", None):
                    raise _raw_tuple(name, width)
        result = {name: np.empty(length, dtype=np.float64) for name in self._outputs}
        self._plan = plan_of_times
        try:
            for i in range(length):
                row = {name: values[i] for name, values in columns.items()}
                values = self.append(row)
                for name, value in values.items():
                    try:
                        result[name][i] = value
                    except ValueError:
                        if isinstance(value, (tuple, list)):
                            raise _raw_tuple(name, len(value)) from None
                        raise
        finally:
            self._plan = plan
        return result


class NumpyAdapter:
    """Zero-copy where possible NumPy input/output adapter

    Parameters
    ----------
    Input series and configuration values are accepted by the constructor.

    Returns
    -------
    NumpyAdapter
        A persistent native-backed indicator adapter.
    """

    @staticmethod
    def input(values: object, *, column: object = None) -> object:
        """Convert an array-like input to contiguous float64 values

        Parameters
        ----------
        values : object
            Input values or the aligned result container.

        Returns
        -------
        object
            Updated state, converted values, or aligned output.
        """
        dates = dates_as_float64(one_column(values, column))
        return as_float64_series(values, column=column) if dates is None else dates

    @staticmethod
    def output(values: object) -> object:
        """Return contiguous float64 NumPy output

        Parameters
        ----------
        values : object
            Input values or the aligned result container.

        Returns
        -------
        object
            Updated state, converted values, or aligned output.
        """
        return np.ascontiguousarray(values, dtype=np.float64)


class PythonListAdapter:
    """Adapter for Python sequences, with explicit list conversion

    Parameters
    ----------
    Input series and configuration values are accepted by the constructor.

    Returns
    -------
    PythonListAdapter
        A persistent native-backed indicator adapter.
    """

    @staticmethod
    def input(values: object, *, column: object = None) -> object:
        """Convert a Python sequence to contiguous float64 values

        Parameters
        ----------
        values : object
            Input values or the aligned result container.

        Returns
        -------
        object
            Updated state, converted values, or aligned output.
        """
        dates = dates_as_float64(one_column(values, column))
        return as_float64_series(values, column=column) if dates is None else dates

    @staticmethod
    def output(values: object) -> object:
        """Return output as a Python list of floats

        Parameters
        ----------
        values : object
            Input values or the aligned result container.

        Returns
        -------
        object
            Updated state, converted values, or aligned output.
        """
        return np.asarray(values, dtype=np.float64).tolist()


class ArrowAdapter:
    """Optional Apache Arrow adapter; import is deferred until use

    Parameters
    ----------
    Input series and configuration values are accepted by the constructor.

    Returns
    -------
    ArrowAdapter
        A persistent native-backed indicator adapter.
    """

    @staticmethod
    def _module() -> object:
        """Execute the _module operation through the native Rust implementation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        try:
            import pyarrow as pa
        except ImportError as error:
            raise ImportError(
                "ArrowAdapter requires the 'arrow' extra (pyarrow)"
            ) from error
        return pa

    @classmethod
    def input(cls, values: object, *, column: object = None) -> object:
        """Execute the input operation through the native Rust implementation.

        Parameters
        ----------
        values : object
            Input values processed in chronological order.
        column : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        pa = cls._module()
        if isinstance(values, pa.Table):
            if column is None:
                if values.num_columns != 1:
                    raise ValueError("column is required for multi-column Arrow tables")
                column = values.column_names[0]
            values = values[column]
        if isinstance(values, pa.ChunkedArray):
            values = values.combine_chunks()
        if (dates := dates_as_float64(values)) is not None:
            return dates
        return np.ascontiguousarray(
            values.to_numpy(zero_copy_only=False), dtype=np.float64
        )

    @classmethod
    def output(cls, values: object) -> object:
        """Convert values to an Arrow array

        Parameters
        ----------
        values : object
            Input values or the aligned result container.

        Returns
        -------
        object
            Updated state, converted values, or aligned output.
        """
        return cls._module().array(np.asarray(values, dtype=np.float64))


class PolarsAdapter:
    """Optional Polars adapter; import is deferred until use

    Parameters
    ----------
    Input series and configuration values are accepted by the constructor.

    Returns
    -------
    PolarsAdapter
        A persistent native-backed indicator adapter.
    """

    @staticmethod
    def _module() -> object:
        """Execute the _module operation through the native Rust implementation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        try:
            import polars as pl
        except ImportError as error:
            raise ImportError(
                "PolarsAdapter requires the 'polars' extra (polars)"
            ) from error
        return pl

    @classmethod
    def input(cls, values: object, *, column: object = None) -> object:
        """Execute the input operation through the native Rust implementation.

        Parameters
        ----------
        values : object
            Input values processed in chronological order.
        column : object
            Input parameter or configuration value for this operation.

        Returns
        -------
        object
            The updated adapter, native value, aligned output array, or execution node.
        """
        pl = cls._module()
        if isinstance(values, pl.DataFrame):
            if column is None:
                if values.width != 1:
                    raise ValueError(
                        "column is required for multi-column Polars frames"
                    )
                column = values.columns[0]
            values = values.get_column(column)
        if (dates := dates_as_float64(values)) is not None:
            return dates
        return np.ascontiguousarray(values.to_numpy(), dtype=np.float64)

    @classmethod
    def output(cls, values: object, name: object = "value") -> object:
        """Convert values to a Polars Series

        Parameters
        ----------
        values : object
            Input values or the aligned result container.

        Returns
        -------
        object
            Updated state, converted values, or aligned output.
        """
        return cls._module().Series(name, values)


def adapt_input(
    values: object, *, adapter: object = "numpy", column: object = None
) -> object:
    """Convert one input through a named adapter.

    Dates become Unix nanoseconds, whatever their unit is, and float64 rounds these by
    up to 128. For a ``timestamp`` hand over the column itself, which is exact.

    Parameters
    ----------
    values : array-like
        Input values or a supported table/series container.
    adapter : str, optional
        ``numpy``, ``list``, ``arrow``, or ``polars``.
    column : str, optional
        Column to select from a multi-column container.

    Returns
    -------
    numpy.ndarray
        Contiguous float64 input values.
    """
    return AdapterGateway.input(values, adapter=adapter, column=column)


def adapt_output(
    values: object, *, adapter: object = "numpy", **kwargs: object
) -> object:
    """Convert computed values through a named output adapter.

    Parameters
    ----------
    values : array-like
        Aligned values produced by a pipeline or indicator.
    adapter : str, optional
        ``numpy``, ``list``, ``arrow``, or ``polars``.
    **kwargs : object
        Adapter-specific output options, such as a Polars series name.

    Returns
    -------
    object
        Values represented by the requested container adapter.
    """
    return AdapterGateway.output(values, adapter=adapter, **kwargs)


class AdapterGateway:
    """Single dispatch gateway for supported input and output containers

    Parameters
    ----------
    Input series and configuration values are accepted by the constructor.

    Returns
    -------
    AdapterGateway
        A persistent native-backed indicator adapter.
    """

    _adapters = {
        "numpy": NumpyAdapter,
        "list": PythonListAdapter,
        "arrow": ArrowAdapter,
        "polars": PolarsAdapter,
    }

    @classmethod
    def register(cls, name: str, adapter: type) -> None:
        """Register an adapter implementing ``input`` and ``output``.

        Parameters
        ----------
        name : str
            Name used by :meth:`input` and :meth:`output`.
        adapter : type
            Adapter class exposing callable ``input`` and ``output`` methods.

        Returns
        -------
        None
            The adapter is installed in the process-local registry.
        """
        if not name or not hasattr(adapter, "input") or not hasattr(adapter, "output"):
            raise TypeError("adapter must provide input() and output()")
        cls._adapters[name] = adapter

    @classmethod
    def input(
        cls, values: object, *, adapter: object = "numpy", column: object = None
    ) -> object:
        """Convert an input container through a registered adapter.

        Parameters
        ----------
        values : object
            Array-like data or a supported table/series container.
        adapter : str, optional
            Registered adapter name.
        column : str, optional
            Column selected from a multi-column container.

        Returns
        -------
        object
            Normalized input accepted by the execution pipeline.
        """
        try:
            adapter_cls = cls._adapters[adapter]
        except KeyError as error:
            raise ValueError(f"unknown adapter: {adapter}") from error
        return adapter_cls.input(values, column=column)

    @classmethod
    def output(
        cls, values: object, *, adapter: object = "numpy", **kwargs: object
    ) -> object:
        """Convert values to a registered output container.

        Parameters
        ----------
        values : object
            Aligned values produced by an indicator or pipeline.
        adapter : str, optional
            Registered adapter name.
        **kwargs : object
            Adapter-specific output options.

        Returns
        -------
        object
            Values represented by the requested output container.
        """
        try:
            adapter_cls = cls._adapters[adapter]
        except KeyError as error:
            raise ValueError(f"unknown adapter: {adapter}") from error
        return adapter_cls.output(values, **kwargs)
