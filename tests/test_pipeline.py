"""Correctness tests for the causal pipeline graph.

The load-bearing property is that every stateful node is stepped **exactly
once per bar**. A node stepped twice would advance its indicator state twice
and silently corrupt every later value, so these tests count steps with a spy
rather than only comparing outputs.

The tests ``test_taf10_r*`` hold the rules of
``tests/api/pipeline_rules/logic.json`` on random graphs. ``LOGIC_CASES`` sets
how many; a failure names the seed of its graph. Those named ``test_taf15_r*`` do
so on random columns, and a failure names the smallest one.
"""

import contextlib
import copy
import inspect
import math
import os
import pathlib
import random
import re
import signal
import struct
from decimal import Decimal

import numpy as np
import pandas as pd
import polars as pl
import pyarrow as pa
import pytest

import taflow
from taflow import (
    AverageTrueRange,
    BollingerBands,
    ExponentialMovingAverage,
    PremiumDiscount,
    RollingCorrelation,
    RollingMinMaxIndex,
    RollingVariance,
    SimpleMovingAverage,
)
from taflow.op import SessionFlags, TAExpr, TAPipeline


class SpyState:
    """Wraps an indicator and counts how many times it is stepped."""

    def __init__(self, inner):
        self.inner = inner
        self.steps = 0

    def append(self, *args):
        self.steps += 1
        self.inner.append(*args)
        return self

    @property
    def value(self):
        return self.inner.value

    def reset(self):
        self.steps = 0
        self.inner.reset()


@pytest.fixture
def bars():
    rng = np.random.default_rng(20260808)
    close = np.cumsum(rng.normal(0, 1, 500)) + 100.0
    high = close + rng.random(500)
    low = close - rng.random(500)
    return high, low, close


def test_shared_node_steps_once_per_bar(bars):
    """One indicator feeding several outputs is stepped once, not once per output."""
    _, _, close = bars
    pipe = TAPipeline()
    spy = SpyState(ExponentialMovingAverage(timeperiod=10))
    node = pipe.indicator("ema", spy, pipe.source("close"))

    # Four distinct consumers of the same node.
    pipe.output("direct", node)
    pipe.output("plus", pipe.expression("plus", node + 1.0))
    pipe.output("scaled", pipe.expression("scaled", node * 2.0))
    pipe.output("nested", pipe.expression("nested", (node + node) / (node + 1.0)))

    pipe.extend({"close": close})
    assert spy.steps == len(close)


def test_chained_indicators_step_once_each(bars):
    """An indicator consuming another indicator advances both exactly once."""
    _, _, close = bars
    pipe = TAPipeline()
    first = SpyState(ExponentialMovingAverage(timeperiod=5))
    second = SpyState(SimpleMovingAverage(timeperiod=7))

    a = pipe.indicator("ema", first, pipe.source("close"))
    b = pipe.indicator("sma_of_ema", second, a)
    pipe.output("a", a)
    pipe.output("b", b)
    pipe.output("spread", pipe.expression("spread", a - b))

    pipe.extend({"close": close})
    assert first.steps == len(close)
    assert second.steps == len(close)


def test_multi_input_indicator_steps_once(bars):
    """A three-input indicator sharing sources with others steps once per bar."""
    high, low, close = bars
    pipe = TAPipeline()
    atr = SpyState(AverageTrueRange(timeperiod=14))
    ema = SpyState(ExponentialMovingAverage(timeperiod=10))

    h, l, c = pipe.source("high"), pipe.source("low"), pipe.source("close")
    atr_node = pipe.indicator("atr", atr, h, l, c)
    ema_node = pipe.indicator("ema", ema, c)

    pipe.output("atr", atr_node)
    pipe.output("ratio", pipe.expression("ratio", ema_node / atr_node))
    pipe.output("band", pipe.expression("band", ema_node + 2.0 * atr_node))

    pipe.extend({"high": high, "low": low, "close": close})
    assert atr.steps == len(close)
    assert ema.steps == len(close)


def test_append_steps_once_per_call(bars):
    """Bar-at-a-time dispatch also steps a shared node exactly once."""
    _, _, close = bars
    pipe = TAPipeline()
    spy = SpyState(SimpleMovingAverage(timeperiod=4))
    node = pipe.indicator("sma", spy, pipe.source("close"))
    pipe.output("a", node)
    pipe.output("b", pipe.expression("b", node * 3.0))

    for i, value in enumerate(close[:50], start=1):
        pipe.append({"close": float(value)})
        assert spy.steps == i


def test_pipeline_matches_standalone_indicator(bars):
    """Graph output equals driving the same indicator directly."""
    _, _, close = bars
    pipe = TAPipeline()
    node = pipe.indicator("ema", ExponentialMovingAverage(timeperiod=12),
                          pipe.source("close"))
    pipe.output("ema", node)
    from_pipeline = pipe.extend({"close": close})["ema"]

    standalone = ExponentialMovingAverage(timeperiod=12)
    standalone.extend(close)
    expected = standalone.compute()

    np.testing.assert_array_equal(from_pipeline, expected)


def test_extend_equals_repeated_append(bars):
    """Column dispatch and bar dispatch agree bitwise."""
    high, low, close = bars

    def build():
        pipe = TAPipeline()
        h, l, c = pipe.source("high"), pipe.source("low"), pipe.source("close")
        atr = pipe.indicator("atr", AverageTrueRange(timeperiod=14), h, l, c)
        ema = pipe.indicator("ema", ExponentialMovingAverage(timeperiod=20), c)
        pipe.output("atr", atr)
        pipe.output("z", pipe.expression("z", (c - ema) / atr))
        return pipe

    bulk = build().extend({"high": high, "low": low, "close": close})

    stepwise = build()
    rows = {"atr": [], "z": []}
    for h, l, c in zip(high, low, close):
        out = stepwise.append({"high": float(h), "low": float(l), "close": float(c)})
        rows["atr"].append(out["atr"])
        rows["z"].append(out["z"])

    for key in ("atr", "z"):
        np.testing.assert_array_equal(bulk[key], np.array(rows[key]))


def test_chunked_extend_matches_single_extend(bars):
    """Splitting the input across extend calls does not change results."""
    _, _, close = bars

    def build():
        pipe = TAPipeline()
        node = pipe.indicator("ema", ExponentialMovingAverage(timeperiod=15),
                              pipe.source("close"))
        pipe.output("ema", node)
        return pipe

    whole = build().extend({"close": close})["ema"]

    chunked, pipe = [], build()
    for start in range(0, len(close), 37):
        chunked.append(pipe.extend({"close": close[start:start + 37]})["ema"])

    np.testing.assert_array_equal(whole, np.concatenate(chunked))


def test_reset_restores_initial_state(bars):
    """reset() clears stateful nodes so a replay reproduces the first run."""
    _, _, close = bars
    pipe = TAPipeline()
    node = pipe.indicator("ema", ExponentialMovingAverage(timeperiod=9),
                          pipe.source("close"))
    pipe.output("ema", node)

    first = pipe.extend({"close": close})["ema"]
    pipe.reset()
    second = pipe.extend({"close": close})["ema"]

    np.testing.assert_array_equal(first, second)


def test_warmup_is_nan_and_length_is_preserved(bars):
    """Outputs stay aligned with inputs, warm-up reported as NaN."""
    _, _, close = bars
    pipe = TAPipeline()
    node = pipe.indicator("sma", SimpleMovingAverage(timeperiod=30),
                          pipe.source("close"))
    pipe.output("sma", node)

    result = pipe.extend({"close": close})["sma"]
    assert len(result) == len(close)
    assert np.all(np.isnan(result[:29]))
    assert not np.isnan(result[29])


def test_outputs_property_lists_registered_names(bars):
    _, _, close = bars
    pipe = TAPipeline()
    node = pipe.indicator("sma", SimpleMovingAverage(timeperiod=5),
                          pipe.source("close"))
    pipe.output("a", node)
    pipe.output("b", pipe.expression("b", node + 1.0))
    assert set(pipe.outputs) == {"a", "b"}


def test_mismatched_input_lengths_raise():
    pipe = TAPipeline()
    node = pipe.indicator("sma", SimpleMovingAverage(timeperiod=3),
                          pipe.source("close"))
    pipe.output("sma", node)
    with pytest.raises(ValueError):
        pipe.extend({"close": [1.0, 2.0, 3.0], "other": [1.0, 2.0]})


def test_indicator_constructors_reject_legacy_series_arguments():
    """Historical inputs belong to extend, never indicator construction."""
    with pytest.raises(TypeError):
        ExponentialMovingAverage([])
    with pytest.raises(TypeError):
        AverageTrueRange([], [], [])


def test_unreachable_node_is_not_stepped(bars):
    """A node no output depends on is never advanced.

    This documents real behaviour that is easy to trip over: the graph is
    demand-driven from the registered outputs, so an indicator built but not
    wired to an output stays at bar zero. Register it as an output (or make
    something depend on it) if its state must track the feed.
    """
    _, _, close = bars
    pipe = TAPipeline()
    used = SpyState(SimpleMovingAverage(timeperiod=5))
    unused = SpyState(SimpleMovingAverage(timeperiod=5))

    pipe.output("used", pipe.indicator("used", used, pipe.source("close")))
    pipe.indicator("unused", unused, pipe.source("close"))

    pipe.extend({"close": close})
    assert used.steps == len(close)
    assert unused.steps == 0


def test_chained_indicator_propagates_warmup_nan(bars):
    """The default: a node is fed the warm-up NaN of its input like any value.

    A running-sum indicator does ``sum += new - old``; once ``sum`` is NaN it
    stays NaN, so SMA/VAR/STDDEV of a warming-up node give NaN on every bar.
    ``skip_nan=True`` keeps the NaN away from the state.
    """
    _, _, close = bars
    pipe = TAPipeline()
    ema = pipe.indicator("ema", ExponentialMovingAverage(timeperiod=5),
                         pipe.source("close"))
    chained = pipe.indicator("chained", SimpleMovingAverage(timeperiod=7), ema)
    pipe.output("chained", chained)

    result = pipe.extend({"close": close})["chained"]
    assert np.all(np.isnan(result)), "the default feeds the NaN to the state"

    # The same state, fed only the warmed upstream values, does give numbers.
    upstream = ExponentialMovingAverage(timeperiod=5)
    upstream.extend(close)
    warm = upstream.compute()
    warm = warm[~np.isnan(warm)]
    downstream = SimpleMovingAverage(timeperiod=7)
    downstream.extend(warm)
    assert not np.isnan(downstream.compute()[-1])


# --- The rules of tests/api/pipeline_rules/logic.json on random graphs --------

CASES = int(os.environ.get("LOGIC_CASES", "300"))
FIELDS = ("open", "high", "close", "volume")
NAN = float("nan")


class Pairs:
    """A tuple state of a user: None in its warm-up, and None in the tuple."""

    def __init__(self):
        self.reset()

    def append(self, x):
        self.count += 1
        holds = None if self.count % 3 == 0 else self.count
        self.value = None if self.count < 2 else (x, holds)
        return self

    def reset(self):
        self.count, self.value = 0, None

    def __len__(self):
        return self.count


class Last:
    """A state of a user that returns a number, or None, and has no value."""

    def __init__(self):
        self.count = 0

    def append(self, *values):
        self.count += 1
        return None if self.count % 4 == 0 else values[-1]

    def reset(self):
        self.count = 0

    def __len__(self):
        return self.count


# How to make a state, its number of inputs, and the length of its tuple.
STATES = {
    "sma": (lambda: SimpleMovingAverage(timeperiod=2), 1, 0),
    "ema": (lambda: ExponentialMovingAverage(timeperiod=3), 1, 0),
    "variance": (lambda: RollingVariance(timeperiod=3), 1, 0),
    "correlation": (lambda: RollingCorrelation(timeperiod=3), 2, 0),
    "range": (lambda: AverageTrueRange(timeperiod=2), 3, 0),
    "bands": (lambda: BollingerBands(period=2), 1, 3),
    "indexes": (lambda: RollingMinMaxIndex(timeperiod=3), 1, 2),
    "premium": (lambda: PremiumDiscount(window=2), 1, 2),
    "pairs": (Pairs, 1, 2),
    "last": (Last, 2, 0),
}
OPERATIONS = {
    "+": lambda a, b: a + b,
    "-": lambda a, b: a - b,
    "*": lambda a, b: a * b,
    "/": lambda a, b: a / b if b else NAN,
}


def bits(value):
    """Return what is equal only for the same type and the same bits.

    Every NaN counts as the same one: no caller sees its sign, and Windows
    gives it another one.
    """
    if isinstance(value, (tuple, list)):
        return type(value), [bits(item) for item in value]
    if isinstance(value, np.ndarray):
        return value.dtype, value.shape, [bits(item) for item in value.flat]
    if isinstance(value, float):
        return type(value), struct.pack("<d", math.nan if value != value else value)
    return type(value), repr(value)


@pytest.mark.parametrize("wrap", [lambda x: x, lambda x: (1, [x]), np.array])
def test_bits_forgive_the_sign_of_a_nan_only(wrap):
    nan, other = math.nan, math.copysign(math.nan, -1.0)
    assert struct.pack("<d", nan) != struct.pack("<d", other)
    assert bits(wrap(nan)) == bits(wrap(other))
    for one, two in (
        (nan, 0.0),
        (nan, None),
        (0.0, -0.0),
        (1.0, 1),
        (1.0, math.nextafter(1.0, 2.0)),
        (np.float64(1.0), np.float32(1.0)),
    ):
        assert bits(wrap(one)) != bits(wrap(two)), (one, two)


def draw_graph(rng, skips=False, picks=False):
    """Draw nodes that use only earlier ones, and the nodes that are outputs."""
    spec = [("source", field) for field in rng.sample(FIELDS, rng.randint(1, 3))]
    if rng.random() < 0.5:
        spec.append(("foreign", rng.choice(FIELDS)))
    widths = [0] * len(spec)
    kinds = [kind for kind in STATES if picks or STATES[kind][2] == 0]
    for _ in range(rng.randint(2, 8)):
        numbers = [i for i, width in enumerate(widths) if not width]
        wide = [i for i, width in enumerate(widths) if width]
        # The newest nodes more often, so that graphs get deep.
        some = lambda: rng.choice(numbers[-4:] if rng.random() < 0.6 else numbers)
        what = rng.choice(("state", "state", "op", "op", "neg", "named", "own"))
        width = 0
        if picks and wide and rng.random() < 0.5:
            node = rng.choice(wide)
            at = rng.randrange(-widths[node], widths[node])
            spec.append(("pick", node, at))
        elif what == "state":
            kind = rng.choice(kinds)
            _, inputs, width = STATES[kind]
            skip = skips and rng.random() < 0.7
            spec.append((what, kind, [some() for _ in range(inputs)], skip))
        elif what == "op":
            left, right = ("node", some()), ("node", some())
            constant = ("constant", rng.choice((2, 0.5, 0.0, -1.0)))
            left, right = rng.choice(
                ((left, right), (left, constant), (constant, right))
            )
            spec.append((what, rng.choice("+-*/"), left, right))
        elif what == "named":
            node = rng.choice(wide) if wide and rng.random() < 0.3 else some()
            width = widths[node]
            spec.append((what, node))
        else:
            spec.append((what, some()))
        widths.append(width)
    outputs = {
        f"out{place}": rng.randrange(len(spec)) for place in range(rng.randint(1, 4))
    }
    outputs["last"] = len(spec) - 1
    return spec, widths, outputs


class Graph:
    """The pipeline of a drawn graph, and its states by the place of the node."""

    def __init__(self, spec, outputs):
        self.pipe, other = TAPipeline(), TAPipeline()
        self.states, nodes = {}, []
        for place, (what, *rest) in enumerate(spec):
            if what == "source":
                node = self.pipe.source(rest[0])
            elif what == "foreign":
                node = other.source(rest[0])
            elif what == "state":
                kind, inputs, skip = rest
                self.states[place] = STATES[kind][0]()
                # The default is not written, as in a graph of today.
                more = {"skip_nan": True} if skip else {}
                node = self.pipe.indicator(
                    kind, self.states[place], *(nodes[i] for i in inputs), **more
                )
            elif what == "pick":
                node = nodes[rest[0]][rest[1]]
            elif what == "op":
                left, right = (
                    nodes[value] if kind == "node" else value
                    for kind, value in rest[1:]
                )
                node = OPERATIONS_OF_NODES[rest[0]](left, right)
            elif what == "neg":
                node = -nodes[rest[0]]
            elif what == "named":
                node = self.pipe.expression("named", nodes[rest[0]])
            else:
                inner = nodes[rest[0]]
                node = TAExpr(
                    lambda row, inner=inner: inner.eval(row) + row["own"], (inner,)
                )
            nodes.append(node)
        for name, place in outputs.items():
            self.pipe.output(name, nodes[place])


# Not OPERATIONS: a node is always true, so its division may not ask `if b`.
OPERATIONS_OF_NODES = {**OPERATIONS, "/": lambda a, b: a / b}


class Plain:
    """The same graph without a graph: every bar walks the drawn list in order."""

    def __init__(self, spec, outputs):
        self.spec, self.outputs = spec, outputs
        self.states = {
            place: STATES[rest[0]][0]()
            for place, (what, *rest) in enumerate(spec)
            if what == "state"
        }
        self.needed = set(outputs.values())
        for place in reversed(range(len(spec))):
            if place not in self.needed:
                continue
            what, *rest = spec[place]
            if what == "state":
                self.needed.update(rest[1])
            elif what == "op":
                self.needed.update(at for kind, at in rest[1:] if kind == "node")
            elif what not in ("source", "foreign"):
                self.needed.add(rest[0])
        self.fields = {
            spec[place][1]
            for place in self.needed
            if spec[place][0] in ("source", "foreign")
        }
        self.reads_own = any(spec[place][0] == "own" for place in self.needed)

    def append(self, row):
        values = {}
        for place in sorted(self.needed):
            what, *rest = self.spec[place]
            if what in ("source", "foreign"):
                value = row[rest[0]]
            elif what == "state":
                value = self.step(place, [values[i] for i in rest[1]], rest[2])
            elif what == "pick":
                value = values[rest[0]]
                value = value[rest[1]] if isinstance(value, tuple) else NAN
                value = NAN if value is None else value
            elif what == "op":
                left, right = (
                    values[value] if kind == "node" else value
                    for kind, value in rest[1:]
                )
                value = OPERATIONS[rest[0]](left, right)
            elif what == "neg":
                value = -values[rest[0]]
            elif what == "named":
                value = values[rest[0]]
            else:
                value = values[rest[0]] + row["own"]
            values[place] = value
        return {name: values[place] for name, place in self.outputs.items()}

    def step(self, place, inputs, skip):
        if skip and any(repr(float(value)) == "nan" for value in inputs):
            return NAN
        state = self.states[place]
        value = state.append(*inputs)
        value = state.value if value is state else value
        return NAN if value is None else value

    def reset(self):
        for state in self.states.values():
            state.reset()


def draw_row(rng, nan=0.1):
    """Draw one bar; `own` is the field that only a function of a user reads."""

    def draw():
        if rng.random() < nan:
            return NAN
        if rng.random() < 0.02:
            return float("inf")
        value = rng.choice((1.0, 2.0, -0.0, 0.0, 3, round(rng.uniform(-9, 9), 2)))
        return np.float64(value) if rng.random() < 0.3 else value

    return {field: draw() for field in (*FIELDS, "own")}


class CountingRow(dict):
    """A bar that counts how often each field is read."""

    def __init__(self, *args):
        super().__init__(*args)
        self.reads = dict.fromkeys((*FIELDS, "own"), 0)

    def __getitem__(self, field):
        self.reads[field] += 1
        return super().__getitem__(field)


def steps(graph):
    return {place: len(state) for place, state in graph.states.items()}


def same_steps(graph, plain):
    assert steps(graph) == steps(plain), "steps of the states"


def same_bar(graph, plain, row):
    expected = {name: bits(value) for name, value in plain.append(row).items()}
    got = {name: bits(value) for name, value in graph.pipe.append(row).items()}
    assert got == expected, f"bar {row}"
    same_steps(graph, plain)


def same_columns(graph, plain, rows):
    columns = {name: np.array([row[name] for row in rows], float) for name in rows[0]}
    result = graph.pipe.extend(columns)
    expected = [
        plain.append({name: values[bar] for name, values in columns.items()})
        for bar in range(len(rows))
    ]
    for name, values in result.items():
        column = np.array([bar[name] for bar in expected], np.float64)
        assert values.dtype == np.float64
        assert bits(values) == bits(column), f"column {name} of {rows}"
    same_steps(graph, plain)


def play(rng, spec, widths, outputs, nan=0.1):
    """Mix append, extend and reset, and compare after each of them."""
    graph, plain = Graph(spec, outputs), Plain(spec, outputs)
    raw = any(widths[place] for place in outputs.values())
    for _ in range(rng.randint(2, 6)):
        what = rng.choice(("append", "append", "extend", "extend", "reset"))
        if what == "reset":
            graph.pipe.reset()
            plain.reset()
            same_steps(graph, plain)
        elif what == "append" or raw:
            for _ in range(rng.randint(1, 5)):
                same_bar(graph, plain, draw_row(rng, nan))
        else:
            rows = [draw_row(rng, nan) for _ in range(rng.randint(1, 8))]
            same_columns(graph, plain, rows)


def every_graph(rule, example):
    """Run the example of the rule, then the test on LOGIC_CASES random graphs."""

    def decorate(test):
        def run():
            with np.errstate(all="ignore"):
                try:
                    example()
                except AssertionError as error:
                    raise AssertionError(f"{rule}: its example: {error}") from error
                for seed in range(CASES):
                    try:
                        test(random.Random(seed))
                    except Exception as error:
                        text = f"{rule}: graph {seed}: {type(error).__name__}: {error}"
                        raise AssertionError(text) from error

        run.__name__, run.__doc__ = test.__name__, test.__doc__
        return run

    return decorate


def example_r1():
    pipe = TAPipeline()
    for field in ("close", "volume"):
        state = SimpleMovingAverage(timeperiod=2)
        pipe.output(field, pipe.indicator(field, state, pipe.source(field)))
    pipe.append({"close": 1.0, "volume": 1.0})
    with pytest.raises(KeyError) as error:
        pipe.append({"close": 9.0})
    assert error.value.args == ("volume",)
    assert pipe.append({"close": 3.0, "volume": 5.0}) == {"close": 2.0, "volume": 3.0}


@every_graph("TAF10-R1", example_r1)
def test_taf10_r1_a_refused_bar_leaves_no_trace(rng):
    """After a missing field the graph equals one that never saw the bar."""
    spec, widths, outputs = draw_graph(rng, skips=True, picks=True)
    graph, twin = Graph(spec, outputs), Graph(spec, outputs)
    plain = Plain(spec, outputs)
    raw = any(widths[place] for place in outputs.values())
    for _ in range(rng.randint(2, 8)):
        row = draw_row(rng)
        gone = set(rng.sample(FIELDS, rng.randint(1, 2))) if rng.random() < 0.5 else ()
        kept = CountingRow({name: row[name] for name in row if name not in gone})
        missing = plain.fields.intersection(gone)
        if missing:
            with pytest.raises(KeyError) as error:
                if raw or rng.random() < 0.5:
                    graph.pipe.append(kept)
                else:
                    graph.pipe.extend({name: [kept[name]] * 2 for name in kept})
            assert error.value.args[0] in missing
        else:
            got = graph.pipe.append(kept)
            if not plain.reads_own:  # The function of a user reads for itself.
                reads = {field: count for field, count in kept.reads.items() if count}
                assert reads == dict.fromkeys(plain.fields, 1)
            for other in (twin.pipe, plain):
                expected = other.append(row)
                assert {name: bits(got[name]) for name in got} == {
                    name: bits(expected[name]) for name in expected
                }
        same_steps(graph, twin)
        same_steps(graph, plain)


def skipping(period, values, **more):
    pipe, state = TAPipeline(), SimpleMovingAverage(timeperiod=period)
    pipe.output("sma", pipe.indicator("sma", state, pipe.source("close"), **more))
    return pipe.extend({"close": values})["sma"], len(state)


def example_r2():
    values, count = skipping(2, [1.0, 3.0, NAN, 5.0], skip_nan=True)
    np.testing.assert_array_equal(values, [NAN, 2.0, NAN, 4.0])
    assert count == 3


@every_graph("TAF10-R2", example_r2)
def test_taf10_r2_a_nan_input_is_skipped(rng):
    """A node with skip_nan makes no step on NaN and gives NaN for the bar."""
    spec, widths, outputs = draw_graph(rng, skips=True, picks=rng.random() < 0.5)
    play(rng, spec, widths, outputs, nan=0.3)


def example_r3():
    values, count = skipping(2, [1.0, NAN, 5.0, 7.0, 9.0])
    assert np.isnan(values).all()
    assert count == 5


@every_graph("TAF10-R3", example_r3)
def test_taf10_r3_the_default_changes_nothing(rng):
    """Without skip_nan and node[i] a graph is the plain evaluation."""
    play(rng, *draw_graph(rng))


def example_r4():
    pipe, state = TAPipeline(), BollingerBands(period=2)
    bands = pipe.indicator("bands", state, pipe.source("close"))
    for place in range(3):
        pipe.output(str(place), bands[place])
    result = pipe.extend({"close": [1.0, 1.0]})
    for values in result.values():
        np.testing.assert_array_equal(values, [NAN, 1.0])
    assert len(state) == 2


@every_graph("TAF10-R4", example_r4)
def test_taf10_r4_a_pick_is_one_output_of_the_node(rng):
    """A pick is the item of the tuple, and the node steps once for all picks."""
    play(rng, *draw_graph(rng, picks=True))


def example_r5():
    pipe, state = TAPipeline(), BollingerBands(period=2)
    pipe.output("bands", pipe.indicator("b", state, pipe.source("close")))
    with pytest.raises(ValueError, match=r"'bands'.*node\[i\]"):
        pipe.extend({"close": [1.0, 2.0, 3.0]})
    assert len(state) == 0


@every_graph("TAF10-R5", example_r5)
def test_taf10_r5_extend_names_the_raw_tuple_output(rng):
    """The error comes before the first step when the state is of TAFlow."""
    spec, widths, outputs = draw_graph(rng, picks=True)
    kind = rng.choice([kind for kind in STATES if STATES[kind][2]])
    spec.append(("state", kind, [0], False))
    for _ in range(rng.randint(0, 2)):
        spec.append(("named", len(spec) - 1))
    outputs = {**outputs, "raw": len(spec) - 1}
    widths += [STATES[kind][2]] * (len(spec) - len(widths))

    def kind_of(place):
        while spec[place][0] == "named":
            place = spec[place][1]
        return spec[place][1]

    names = {name for name, place in outputs.items() if widths[place]}
    known = any(kind_of(outputs[name]) != "pairs" for name in names)
    graph, plain = Graph(spec, outputs), Plain(spec, outputs)
    before = [draw_row(rng) for _ in range(rng.randint(0, 2))]
    for row in before:
        same_bar(graph, plain, row)
    rows = [draw_row(rng) for _ in range(3)]
    with pytest.raises(ValueError) as error:
        graph.pipe.extend({name: [row[name] for row in rows] for name in rows[0]})
    assert any(f"output {name!r}" in str(error.value) for name in names)
    assert "node[i]" in str(error.value)
    if known:
        same_steps(graph, plain)
        same_bar(graph, plain, rows[0])
    empty = graph.pipe.extend({name: [] for name in rows[0]})
    assert {name: len(values) for name, values in empty.items()} == dict.fromkeys(
        outputs, 0
    )


def example_r6():
    pipe, state = TAPipeline(), SimpleMovingAverage(timeperiod=2)
    pipe.output("sma", pipe.indicator("sma", state, pipe.source("close")))
    pipe.source("volume")
    pipe.append({"close": 1.0})
    assert len(state) == 1


@every_graph("TAF10-R6", example_r6)
def test_taf10_r6_a_field_nobody_needs_may_be_missing(rng):
    """A bar with only the needed fields is taken, by append and by extend."""
    spec, widths, outputs = draw_graph(rng, skips=True, picks=True)
    graph, plain = Graph(spec, outputs), Plain(spec, outputs)
    needed = plain.fields | ({"own"} if plain.reads_own else set())
    if not needed:
        return
    for _ in range(3):
        row = draw_row(rng)
        same_bar(graph, plain, {name: row[name] for name in needed})
    if not any(widths[place] for place in outputs.values()):
        rows = [draw_row(rng) for _ in range(3)]
        same_columns(
            graph, plain, [{name: row[name] for name in needed} for row in rows]
        )


def example_r7():
    pipe, close = TAPipeline(), [1.0, 2.0, 3.0, 4.0, 5.0]
    first = pipe.indicator("a", SimpleMovingAverage(timeperiod=3), pipe.source("close"))
    second = SimpleMovingAverage(timeperiod=2)
    pipe.output("b", pipe.indicator("b", second, first, skip_nan=True))
    result = pipe.extend({"close": close})["b"]
    np.testing.assert_array_equal(result, [NAN, NAN, NAN, 2.5, 3.5])


@every_graph("TAF10-R7", example_r7)
def test_taf10_r7_a_chained_node_recovers(rng):
    """A node with skip_nan is its state on the bars without a NaN input."""
    length = rng.randint(20, 40)
    close = [round(rng.uniform(1, 9), 2) for _ in range(length)]
    for _ in range(rng.randint(0, 2)):
        close[rng.randrange(length)] = NAN
    make, inputs = rng.choice(
        (
            (lambda: SimpleMovingAverage(timeperiod=4), 1),
            (lambda: ExponentialMovingAverage(timeperiod=4), 1),
            (lambda: RollingVariance(timeperiod=5), 1),
            (lambda: RollingCorrelation(timeperiod=4), 2),
            (lambda: AverageTrueRange(timeperiod=3), 3),
        )
    )
    pipe = TAPipeline()
    source = pipe.source("close")
    ways = [
        pipe.indicator(
            f"input {place}",
            SimpleMovingAverage(timeperiod=rng.randint(2, 6)),
            source,
            skip_nan=True,
        )
        for place in range(inputs)
    ]
    state = make()
    for place, way in enumerate(ways):
        pipe.output(f"input {place}", way)
    pipe.output("chained", pipe.indicator("chained", state, *ways, skip_nan=True))
    cut = rng.randint(1, length - 1)
    parts = [pipe.extend({"close": close[:cut]}), pipe.extend({"close": close[cut:]})]
    result = {name: np.concatenate([p[name] for p in parts]) for name in parts[0]}
    fed = np.stack([result[f"input {place}"] for place in range(inputs)])
    assert np.isnan(fed[:, np.isnan(close)]).all(), "an old value came back"
    whole = ~np.isnan(fed).any(axis=0)
    alone = make().extend(*fed[:, whole]).compute()
    assert result["chained"][whole].tobytes() == alone.tobytes()
    assert np.isnan(result["chained"][~whole]).all()
    assert len(state) == whole.sum()
    if whole.sum() > 6:
        assert not np.isnan(alone[-1])


# --- Single cases --------------------------------------------------------------


@contextlib.contextmanager
def time_limit(seconds=5):
    """Stop what would run for ever: a node must not turn into an iterator."""
    if not hasattr(signal, "SIGALRM"):  # Windows: there CI has the only limit.
        yield
        return

    def stop(_signal, _frame):
        raise TimeoutError(f"not done after {seconds} s")

    before = signal.signal(signal.SIGALRM, stop)
    signal.setitimer(signal.ITIMER_REAL, seconds)
    try:
        yield
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, before)


def one_node(state, *fields, **more):
    pipe = TAPipeline()
    node = pipe.indicator("node", state, *map(pipe.source, fields or ["x"]), **more)
    return pipe, node


@pytest.mark.parametrize(
    "wrap",
    [
        lambda pipe, node: node,
        lambda pipe, node: pipe.expression("c", node),
        lambda pipe, node: TAExpr(lambda row: 1.0, (node,)),
        lambda pipe, node: pipe.expression("c", pipe.expression("d", -node)),
    ],
    ids=["source", "named source", "dependency of a user", "named twice"],
)
@pytest.mark.parametrize("foreign", [False, True])
def test_every_way_to_a_field_is_read_before_the_first_step(wrap, foreign):
    pipe, node = one_node(Last(), "x")
    owner = TAPipeline() if foreign else pipe
    pipe.output("first", node)
    pipe.output("second", wrap(pipe, owner.source("late")))
    with pytest.raises(KeyError) as error:
        pipe.append({"x": 1.0})
    assert error.value.args == ("late",)
    assert len(node.state) == 0


def test_an_output_added_or_replaced_after_bars_changes_the_needed_fields():
    pipe, node = one_node(Last(), "x")
    pipe.output("a", node)
    pipe.append({"x": 1.0})
    pipe.output("b", pipe.source("y"))
    with pytest.raises(KeyError, match="y"):
        pipe.append({"x": 2.0})
    assert len(node.state) == 1
    pipe.output("b", pipe.source("z"))
    assert pipe.append({"x": 2.0, "z": 5.0}) == {"a": 2.0, "b": 5.0}
    assert pipe.outputs == ("a", "b")


def test_a_shared_expression_is_walked_once():
    pipe = TAPipeline()
    node = pipe.source("x")
    for _ in range(40):
        node = node + node
        # The name of an expression holds the names of both sides.
        node.name = "x"
    pipe.output("sum", node)
    with time_limit():
        assert pipe.append({"x": 1.0}) == {"sum": 2.0**40}


def test_a_long_chain_does_not_meet_the_recursion_limit():
    pipe = TAPipeline()
    node = pipe.source("x")
    for _ in range(5000):
        node = node + 1
        node.name = "x"
    pipe.output("sum", node)
    assert pipe.append({"x": 1.0}) == {"sum": 5001.0}


def test_a_deep_copy_goes_on_alone():
    pipe, node = one_node(Last(), "x")
    pipe.output("node", node)
    pipe.append({"x": 1.0})
    twin = copy.deepcopy(pipe)
    twin.append({"x": 2.0})
    # The original state is still on its first bar: its fourth gives None.
    values = [pipe.append({"x": 3.0})["node"] for _ in range(3)]
    np.testing.assert_array_equal(values, [3.0, 3.0, NAN])


def test_a_function_of_a_user_gets_the_row_itself():
    seen = []
    pipe = TAPipeline()
    pipe.output("x", TAExpr(lambda row: seen.append(row) or 1.0, (pipe.source("x"),)))
    row = {"x": 1.0, "only the function knows": 2.0}
    pipe.append(row)
    assert seen[0] is row


def test_the_operands_run_from_left_to_right():
    ran = []

    def user(name):
        return TAExpr(lambda row: ran.append(name) or 1.0)

    pipe = TAPipeline()
    pipe.output("sum", (user("a") + user("b")) * user("c") + pipe.source("d"))
    pipe.output("late", pipe.source("e"))
    with pytest.raises(KeyError, match="d"):
        pipe.append({})
    pipe.append({"d": 1.0, "e": 1.0})
    assert ran == ["a", "b", "c"]


def test_an_output_that_is_no_expr_still_works():
    class Double:
        deps = ()

        def eval(self, row):
            return row["x"] * 2

    pipe = TAPipeline()
    pipe.output("double", Double())
    np.testing.assert_array_equal(pipe.extend({"x": [1.0, 2.0]})["double"], [2.0, 4.0])


@pytest.mark.parametrize("kind", [tuple, list])
def test_a_function_of_a_user_runs_once_for_all_picks(kind):
    ran = []
    pair = TAExpr(lambda row: ran.append(row) or kind((1.0, 2.0)))
    pipe = TAPipeline()
    pipe.output("sum", pair[0] + pair[1])
    assert pipe.append({}) == {"sum": 3.0}
    assert len(ran) == 1
    pipe.output("raw", pipe.expression("raw", pair))
    with pytest.raises(ValueError, match="'raw' gives 2"):
        pipe.extend({"x": [1.0]})


def test_a_field_that_only_a_function_reads_is_seen_late():
    """docs/PIPELINES.md, "What a refused bar leaves behind"."""
    pipe, node = one_node(Last(), "x")
    pipe.output("node", node)
    pipe.output("own", TAExpr(lambda row: row["own"]))
    with pytest.raises(KeyError):
        pipe.append({"x": 1.0})
    assert len(node.state) == 1


def test_a_value_that_a_state_refuses_is_seen_late():
    """docs/PIPELINES.md, "What a refused bar leaves behind"."""
    pipe, node = one_node(Last(), "x")
    refusing = SimpleMovingAverage(timeperiod=2)
    pipe.output("node", node)
    pipe.output("sma", pipe.indicator("sma", refusing, pipe.source("y")))
    with pytest.raises(TypeError):
        pipe.append({"x": 1.0, "y": None})
    assert (len(node.state), len(refusing)) == (1, 0)


def test_extend_keeps_the_bars_before_a_refused_one():
    """docs/PIPELINES.md, "What a refused bar leaves behind"."""
    fields = ("open", "high", "low", "close", "volume", "timestamp")
    pipe, node = one_node(taflow.AverageDailyRange(), *fields)
    pipe.output("range", node)
    with pytest.raises(ValueError, match="NaN"):
        pipe.extend({name: [1.0, 2.0, NAN, 3.0] for name in fields})
    assert len(node.state) == 2


def test_extend_rounds_an_integer_that_is_no_float64():
    """docs/PIPELINES.md, "One bar at a time"."""
    pipe, node = one_node(Last(), "x")
    pipe.output("node", node)
    large = 2**53 + 1
    assert pipe.append({"x": large})["node"] == large
    assert pipe.extend({"x": [large]})["node"][0] == large - 1


def test_reset_resets_the_nodes_of_this_pipeline():
    """docs/PIPELINES.md, "Inspecting and resetting"."""
    pipe, used = one_node(Last(), "x")
    unused = SimpleMovingAverage(timeperiod=2).extend([1.0, 2.0])
    pipe.indicator("unused", unused, pipe.source("x"))
    _, foreign = one_node(Last(), "x")
    pipe.output("used", used)
    pipe.output("foreign", foreign)
    pipe.append({"x": 1.0})
    assert pipe.reset() is pipe
    assert [len(state) for state in (used.state, unused, foreign.state)] == [0, 0, 1]


def test_extend_checks_the_columns_before_the_first_bar():
    pipe, node = one_node(Last(), "x", "y")
    pipe.output("node", node)
    with pytest.raises(KeyError, match="y"):
        pipe.extend({"x": [1.0, 2.0]})
    assert len(node.state) == 0
    for rows in ({}, {"x": []}):
        assert pipe.extend(rows)["node"].shape == (0,)


@pytest.mark.parametrize(
    "value",
    [NAN, np.float64(NAN), np.float32(NAN), np.array(NAN), Decimal("NaN")],
    ids=lambda value: type(value).__name__,
)
def test_skip_nan_knows_every_nan(value):
    pipe, node = one_node(Last(), "x", "y", skip_nan=True)
    pipe.output("node", node)
    assert np.isnan(pipe.append({"x": value, "y": 1.0})["node"])
    assert len(node.state) == 0


@pytest.mark.parametrize(
    "value",
    [
        *("text", "nan", b"", 3, 10**400, True, None, (NAN,), [NAN], {}, object()),
        *(float("inf"), float("-inf"), np.array([1.0, NAN])),
    ],
    ids=lambda value: str(type(value).__name__),
)
def test_skip_nan_steps_on_everything_else(value):
    pipe, node = one_node(Last(), "x", skip_nan=True)
    pipe.output("node", node)
    given = pipe.append({"x": value})["node"]
    # A state that gives None has no result, which is NaN.
    assert given is value or value is None and np.isnan(given)
    assert len(node.state) == 1


def test_no_old_value_comes_back_after_a_skipped_bar():
    pipe, node = one_node(BollingerBands(period=2), "x", skip_nan=True)
    pipe.output("raw", node)
    pipe.output("middle", node[1])
    # The function reads the node after its step, as an expression does.
    pipe.output("read", TAExpr(lambda row: node.eval(row), (node,)))
    pipe.append({"x": 1.0})
    assert pipe.append({"x": 1.0})["raw"] == (1.0, 1.0, 1.0)
    for value in pipe.append({"x": NAN}).values():
        assert np.isnan(value)
    assert pipe.append({"x": 3.0})["middle"] == 2.0
    pipe.append({"x": NAN})
    pipe.reset()
    for value in pipe.append({"x": 5.0}).values():
        assert np.isnan(value)
    assert pipe.append({"x": 5.0})["middle"] == 5.0


@pytest.mark.parametrize("index", ["0", 1.0, None, slice(0, 2), (0,)])
def test_an_index_that_is_no_int_is_refused_at_once(index):
    for state in (BollingerBands(), Pairs()):
        _, node = one_node(state)
        with pytest.raises(TypeError, match=r"node\[i\] needs an int"):
            node[index]


def test_the_outputs_of_an_indicator_are_known_when_the_graph_is_built():
    pipe, bands = one_node(BollingerBands())
    for index in (3, -4):
        for node in (bands, pipe.expression("named", bands)):
            with pytest.raises(IndexError, match="3 outputs"):
                node[index]
    _, average = one_node(SimpleMovingAverage())
    for node in (average, pipe.expression("named", average), pipe.source("x")):
        with pytest.raises(TypeError, match="one number"):
            node[0]
    # A state with history says it as well as a fresh one.
    _, warm = one_node(BollingerBands(period=2).extend([1.0, 1.0]))
    with pytest.raises(IndexError):
        warm[3]


def test_a_state_of_a_user_shows_its_outputs_with_the_first_tuple():
    pipe, node = one_node(Pairs())
    pipe.output("node", node[2])
    assert np.isnan(pipe.append({"x": 1.0})["node"])
    with pytest.raises(IndexError, match="2 outputs"):
        pipe.append({"x": 2.0})
    assert len(node.state) == 2
    pipe, node = one_node(Last())
    pipe.output("node", node[0])
    with pytest.raises(TypeError, match="float"):
        pipe.append({"x": 1.0})


def test_a_pick_can_be_output_operand_and_input(bars):
    _, _, close = bars
    pipe, state = TAPipeline(), SpyState(BollingerBands(period=5))
    bands = pipe.indicator("bands", state, pipe.source("close"))
    pipe.output("upper", bands[np.int64(0)])
    pipe.output("width", pipe.expression("width", (bands[0] - bands[-1]) / bands[1]))
    smooth = SimpleMovingAverage(timeperiod=3)
    pipe.output("smooth", pipe.indicator("smooth", smooth, bands[1], skip_nan=True))
    result = pipe.extend({"close": close})
    assert state.steps == len(close)

    upper, middle, lower = BollingerBands(period=5).extend(close).compute()
    np.testing.assert_array_equal(result["upper"], upper)
    np.testing.assert_array_equal(result["width"], (upper - lower) / middle)
    expected = SimpleMovingAverage(timeperiod=3).extend(middle[4:]).compute()
    np.testing.assert_array_equal(result["smooth"][4:], expected)


def test_a_profile_gives_a_list_that_can_be_picked_from():
    """Four classes give a list, one number for each hour or day."""
    fields = ("open", "high", "low", "close", "volume", "timestamp")
    pipe, node = one_node(taflow.DayOfWeekReturnProfile(), *fields)
    with pytest.raises(IndexError, match="7 outputs"):
        node[7]
    pipe.output("all", node)
    pipe.output("day", node[4])
    row = dict.fromkeys(fields, 1.0)
    for day in range(9):
        row = {**row, "close": 1.0 + day, "timestamp": day * 86_400_000_000_000}
        bar = pipe.append(row)
    assert bar["all"][4] == bar["day"]
    with pytest.raises(ValueError, match="'all' gives 7"):
        pipe.extend({name: [1.0] for name in fields})


def test_append_keeps_the_raw_tuple():
    pipe, node = one_node(BollingerBands(period=2))
    pipe.output("bands", node)
    assert np.isnan(pipe.append({"x": 1.0})["bands"])
    assert pipe.append({"x": 1.0}) == {"bands": (1.0, 1.0, 1.0)}


def test_an_error_of_a_value_that_is_no_tuple_stays_as_it_is():
    pipe, node = one_node(Last())
    pipe.output("text", pipe.expression("text", TAExpr(lambda row: "no number")))
    with pytest.raises(ValueError, match="could not convert string to float"):
        pipe.extend({"x": [1.0]})


@pytest.mark.parametrize(
    "use",
    [
        tuple,
        list,
        iter,
        set,
        lambda node: [*node],
        lambda node: (lambda *values: values)(*node),
        lambda node: 1.0 in node,
        lambda node: TAExpr(lambda row: 1.0, deps=node),
        lambda node: dict(node),
        lambda node: next(zip(node)),
        lambda node: sum(node),
        reversed,
        len,
    ],
)
@pytest.mark.parametrize("kind", ["indicator", "source", "named", "sum"])
def test_a_node_is_no_series(use, kind):
    pipe, node = one_node(BollingerBands())
    node = {
        "indicator": node,
        "source": pipe.source("x"),
        "named": pipe.expression("named", node),
        "sum": node + 1.0,
    }[kind]
    with time_limit(), pytest.raises(TypeError):
        use(node)
    with time_limit(), pytest.raises(TypeError):
        first, second, third = node


def test_numpy_numbers_work_on_both_sides_of_a_node():
    pipe = TAPipeline()
    node = pipe.source("x")
    with time_limit():
        pipe.output("left", np.float64(2) * node)
        pipe.output("right", node * np.float64(2))
        pipe.output("difference", np.float64(2) - node)
        with np.errstate(invalid="ignore"):
            array = np.array([2.0]) * node
    # numpy multiplies each element with the node, and keeps the array.
    assert isinstance(array, np.ndarray) and array.shape == (1,)
    pipe.output("element", array[0])
    expected = {"left": 6.0, "right": 6.0, "difference": -1.0, "element": 6.0}
    assert pipe.append({"x": 3.0}) == expected


# --- Columns of integers and dates that float64 rounds ------------------------

LARGE = 10**18
NO_TIME = -(2**63)  # The count of NaT.


class Boundary:
    """Session flags as a node: 1 on the first bar and where the id changes."""

    def __init__(self):
        self.reset()

    def append(self, session):
        is_new = not self.seen or bool(session != self.seen[-1])
        self.seen.append(session)
        return float(is_new)

    def reset(self):
        self.seen = []

    def __len__(self):
        return len(self.seen)


def boundaries():
    pipe, node = one_node(Boundary(), "id")
    pipe.output("new", node)
    return pipe, node.state


def objects(ids):
    array = np.empty(len(ids), dtype=object)
    array[:] = ids
    return array


def dates(ids, unit="ns", kind="M8"):
    counts = [NO_TIME if one is None else one for one in ids]
    return np.array(counts, dtype=np.int64).view(f"{kind}[{unit}]")


# How to make a column of ids, None for a missing one.
INTEGERS = {
    "list": list,
    "tuple": tuple,
    "list with nan": lambda ids: [NAN if one is None else one for one in ids],
    "list of numpy": lambda ids: [one if one is None else np.int64(one) for one in ids],
    "objects": objects,
    "pandas objects": lambda ids: pd.Series(objects(ids)),
    "pandas Int64": lambda ids: pd.Series(ids, dtype="Int64"),
    "pandas of pyarrow": lambda ids: pd.Series(ids, dtype="int64[pyarrow]"),
    "polars": lambda ids: pl.Series(ids, dtype=pl.Int64),
    "polars frame": lambda ids: pl.DataFrame({"id": pl.Series(ids, dtype=pl.Int64)}),
    "pyarrow chunks": lambda ids: pa.chunked_array([pa.array(ids, pa.int64())]),
}
WHOLE_INTEGERS = {
    "int64": lambda ids: np.array(ids, dtype=np.int64),
    "big-endian": lambda ids: np.array(ids, dtype=">i8"),
    "every second": lambda ids: np.repeat(np.array(ids, dtype=np.int64), 2)[::2],
    "memoryview": lambda ids: memoryview(np.array(ids, dtype=np.int64)),
    "pandas": lambda ids: pd.Series(ids, dtype=np.int64),
    "pandas frame": lambda ids: pd.DataFrame({"id": np.array(ids, dtype=np.int64)}),
    "pandas category": lambda ids: pd.Series(ids, dtype=np.int64).astype("category"),
    "pyarrow": lambda ids: pa.array(ids, pa.int64()),
}
DATES = {
    "datetime64[ns]": dates,
    "datetime64[us]": lambda ids: dates(ids, "us"),
    "timedelta64[ns]": lambda ids: dates(ids, kind="m8"),
    "big-endian dates": lambda ids: dates(ids).astype(">M8[ns]"),
    "list of datetime64": lambda ids: list(dates(ids)),
    "objects of datetime64": lambda ids: objects(list(dates(ids))),
    "pandas dates": lambda ids: pd.Series(dates(ids)),
    "pandas date index": lambda ids: pd.DatetimeIndex(dates(ids)),
    "polars dates": lambda ids: pl.Series(ids, dtype=pl.Int64).cast(pl.Datetime("ns")),
    "polars dates in UTC": lambda ids: (
        pl.Series(ids, dtype=pl.Int64).cast(pl.Datetime("ns", "UTC"))
    ),
    "pyarrow dates": lambda ids: (
        pa.chunked_array([pa.array(ids, pa.timestamp("ns"))])
    ),
}
FRAMES = ("polars frame", "pandas frame")
IDS = {**INTEGERS, **WHOLE_INTEGERS, **DATES}


def draw_ids(rng, container):
    """Draw ids that are often equal, or one apart where float64 is not."""
    near = rng.choice((0, 2**53 - 2, LARGE, 2**62, -(2**62), -LARGE))
    choices = [near, near, near + 1, near + 2, near + 1024, 5]
    if container not in WHOLE_INTEGERS:
        choices.append(None)
    ids = [rng.choice(choices) for _ in range(rng.randint(1, 10))]
    cuts = sorted(rng.randint(0, len(ids)) for _ in range(rng.randint(0, 3)))
    return container, ids, cuts


def smaller_ids(case):
    container, ids, cuts = case
    for place in range(len(cuts)):
        yield container, ids, cuts[:place] + cuts[place + 1 :]
    for place in range(len(ids)):
        less = ids[:place] + ids[place + 1 :]
        yield container, less, [min(cut, len(less)) for cut in cuts]


def new_sessions(container, ids):
    """The flags by the definition, on the drawn integers."""

    def is_new(before, now):
        if None in (before, now) and container not in DATES:
            return True
        return before != now

    return [True] + [is_new(*pair) for pair in zip(ids, ids[1:])]


def every_column(rule, draw, smaller, keeps):
    """Try LOGIC_CASES drawn cases, and report the smallest one that fails."""

    def fails(case):
        try:
            keeps(case)
        except Exception as error:
            return error
        return None

    for number in range(CASES):
        case = draw(random.Random(number), number)
        if not (error := fails(case)):
            continue
        while less := next(filter(fails, smaller(case)), None):
            case, error = less, fails(less)
        text = " ".join(f"{type(error).__name__}: {error}".split())
        raise AssertionError(f"{rule}: {text}; smallest case {case}") from error


def extend_is_append(case):
    """Extend in parts, append bar by bar, session_flags and the definition agree."""
    container, ids, cuts = case
    make = IDS[container]
    expected = new_sessions(container, ids) if ids else []
    pipe, state = boundaries()
    parts = [
        pipe.extend({"id": make(ids[start:end])})["new"]
        for start, end in zip([0, *cuts], [*cuts, len(ids)])
    ]
    assert np.concatenate(parts).tolist() == expected, "extend"
    ticked, ticks = boundaries()
    missing = NO_TIME if container in DATES else NAN
    for one in ids:
        ticked.append({"id": missing if one is None else one})
    assert len(ticks) == len(state) == len(ids)
    assert all(a == b or a != a and b != b for a, b in zip(ticks.seen, state.seen))
    if container not in FRAMES:
        assert SessionFlags(make(ids)).tolist() == expected, "session_flags"
    # What was seen last still tells the next id from the one beside it.
    if ids and ids[-1] is not None:
        assert pipe.append({"id": ids[-1] + 1})["new"] == 1.0, "then append"


def test_taf15_r5_extend_keeps_the_ids_that_append_keeps():
    """No two ids look like one, in one call, in parts, and beside a missing one."""
    for container, make in IDS.items():
        pipe, _ = boundaries()
        flags = pipe.extend({"id": make([LARGE, LARGE + 1, LARGE + 1])})["new"]
        assert flags.tolist() == [1.0, 1.0, 0.0], f"TAF15-R5: {container}"
        # float64 holds the first id, and not the second one.
        extend_is_append((container, [LARGE, LARGE + 1], [1]))
    names = list(IDS)
    every_column(
        "TAF15-R5",
        lambda rng, number: draw_ids(rng, names[number % len(names)]),
        smaller_ids,
        extend_is_append,
    )


# Columns of numbers that float64 holds.
HELD = {
    "float64": lambda numbers: np.array(numbers, dtype=np.float64),
    "float32": lambda numbers: np.array(numbers, dtype=np.float32),
    "list": lambda numbers: [float(one) for one in numbers],
    "text": lambda numbers: [repr(float(one)) for one in numbers],
    "booleans": lambda numbers: [one > 0 for one in numbers],
    "pandas": lambda numbers: pd.Series(numbers, dtype=np.float64),
    "polars": lambda numbers: pl.Series([float(one) for one in numbers]),
    "mixed": lambda numbers: [LARGE + 1, 0.5, *numbers],
    "int64": lambda numbers: np.array(numbers).astype(np.int64),
    "integers": lambda numbers: [int(one) for one in numbers],
    "dates": lambda numbers: np.array(numbers).astype("M8[D]"),
    "UInt16": lambda numbers: pd.Series(
        [None if one < 0 else int(one) for one in numbers], dtype="UInt16"
    ),
}


def draw_held(rng, number):
    names = list(HELD)
    kind, size = names[number % len(names)], rng.choice((9, 9, 9, 1e4, 1e15, 1e200))
    size = min(size, 6e4 if kind in ("float32", "UInt16") else size)
    if kind in ("int64", "integers", "dates"):
        size = min(size, 1e15)
    numbers = [round(rng.uniform(-size, size), 2) for _ in range(rng.randint(1, 8))]
    return kind, numbers


def smaller_held(case):
    kind, numbers = case
    for place in range(len(numbers)):
        yield kind, numbers[:place] + numbers[place + 1 :]


def held_columns_do_not_change(case):
    """The nodes and the outputs see the float64 of numpy, its type and its bits."""
    kind, numbers = case
    column = HELD[kind](numbers)
    floats = column.to_numpy() if hasattr(column, "to_numpy") else column
    floats = np.asarray(floats, dtype=np.float64)
    pipe, node = one_node(Boundary(), "id")
    pipe.output("new", node)
    pipe.output("sum", pipe.source("id") + pipe.source("id") * 3 - 0.1)
    result = pipe.extend({"id": column})["sum"]
    assert [bits(one) for one in node.state.seen] == [bits(one) for one in floats]
    assert result.tobytes() == (floats + floats * 3 - 0.1).tobytes()


def test_taf15_r6_what_float64_holds_does_not_change():
    """Not its type, not its bits; and no indicator gets another number."""
    held_columns_do_not_change(("list", [100.5, 2.0, -3.25]))
    every_column("TAF15-R6", draw_held, smaller_held, held_columns_do_not_change)


def draw_dates(rng, number):
    names = list(DATES)
    return draw_ids(rng, names[number % len(names)])


def dates_are_exact(case):
    container, ids, _ = case
    expected = new_sessions(container, ids) if ids else []
    assert SessionFlags(DATES[container](ids)).tolist() == expected


def test_taf15_r7_sessions_a_nanosecond_apart_are_two():
    """`session_flags` compares datetime64 by its count, in each container."""
    for container in DATES:
        dates_are_exact((container, [LARGE, LARGE + 1, LARGE + 1, None, None], []))
    every_column("TAF15-R7", draw_dates, smaller_ids, dates_are_exact)


@pytest.mark.parametrize("step", [1, 1024], ids=["rounded", "held"])
def test_an_indicator_gets_the_bits_of_float64_from_large_integers(step):
    rng = np.random.default_rng(5)
    whole = LARGE + step * rng.integers(-2000, 2000, 60).cumsum()
    for name, inputs in nodes_of_taflow().items():
        fields = [field.name for field in inputs]
        results = []
        for column in (whole, whole.astype(np.float64)):
            state = getattr(taflow, name)(**PARAMETERS.get(name, {}))
            pipe, node = one_node(state, *fields)
            pipe.output("raw", TAExpr(lambda row: 0.0, (node,)))
            pipe.extend(dict.fromkeys(fields, column))
            history = state.compute() if hasattr(state, "compute") else state.value
            history = history if isinstance(history, tuple) else (history,)
            results.append([np.asarray(one).tobytes() for one in history])
        assert results[0] == results[1], name


def test_an_expression_of_large_integers_is_exact_until_it_is_an_output():
    start = np.array([LARGE + 1, LARGE + 2]).view("M8[ns]")
    end = np.array([LARGE + 100, LARGE + 1]).view("M8[ns]")
    pipe = TAPipeline()
    pipe.output("length", pipe.source("end") - pipe.source("start"))
    pipe.output("half", pipe.source("end") * 0.5)
    pipe.output("raw", pipe.source("end"))
    result = pipe.extend({"start": start, "end": end})
    assert result["length"].tolist() == [99.0, -1.0]
    floats = end.astype(np.float64)
    assert result["raw"].tobytes() == floats.tobytes()
    assert result["half"].tobytes() == (floats * 0.5).tobytes()


def test_a_missing_id_is_what_it_was_for_a_node():
    pipe, state = boundaries()
    pipe.extend({"id": [LARGE, None, LARGE + 1]})
    assert state.seen[0] == LARGE and state.seen[2] == LARGE + 1
    assert np.isnan(state.seen[1])
    pipe.reset()
    pipe.extend({"id": dates([LARGE + 1, None])})
    assert state.seen == [LARGE + 1, float(NO_TIME)]
    pipe, node = one_node(Boundary(), "id", skip_nan=True)
    pipe.output("new", node)
    result = pipe.extend({"id": [LARGE, None, LARGE + 1]})["new"]
    np.testing.assert_array_equal(result, [1.0, NAN, 1.0])


@pytest.mark.parametrize(
    ("column", "error", "text"),
    [
        ([10**400], OverflowError, "int too large to convert to float"),
        ([[LARGE + 1]], ValueError, "input must be one-dimensional"),
        ([LARGE + 1, "a"], ValueError, "input must be a numeric one-dimensional"),
        ([LARGE + 1, pd.NaT], ValueError, "input must be a numeric one-dimensional"),
        (
            pd.Series(dates([LARGE + 1])).dt.tz_localize("UTC"),
            ValueError,
            "input must be a numeric one-dimensional series",
        ),
        (
            pd.DataFrame({"a": [LARGE + 1], "b": [1]}),
            ValueError,
            "column is required when a dataframe has multiple columns",
        ),
        (pa.array([LARGE + 1, None]), ValueError, "zero_copy_only was True"),
    ],
    ids=["huge", "matrix", "text", "NaT", "time zone", "frame", "pyarrow null"],
)
def test_a_refused_column_says_what_it_said(column, error, text):
    pipe, state = boundaries()
    with pytest.raises(error, match=re.escape(text)):
        pipe.extend({"id": column})
    assert len(state) == 0


# --- What docs/PIPELINES.md says about the classes -----------------------------

ROOT = pathlib.Path(__file__).resolve().parent.parent
PAGE = (ROOT / "docs" / "PIPELINES.md").read_text(encoding="utf-8")
# The default window of FracDiff is longer than the series.
PARAMETERS = {"FracDiff": {"threshold": 0.01}}


def nodes_of_taflow():
    """Return the names and the inputs of the classes that can be a node."""
    return {
        name: list(inspect.signature(cls.append).parameters.values())[1:]
        for name in taflow.indicators.__all__
        if hasattr(cls := getattr(taflow, name), "append")
    }


def gives_numbers(value):
    if isinstance(value, (tuple, list)):
        return all(map(gives_numbers, value))
    return value is not None and value == value


def test_the_page_counts_the_classes():
    classes = nodes_of_taflow()
    assert f"all {len(classes)} classes" in PAGE
    single = sum(len(inputs) == 1 for inputs in classes.values())
    assert f"Of the {single} indicator classes with one input" in PAGE


def test_the_page_names_the_classes_that_never_recover_from_nan():
    rng = np.random.default_rng(1)
    close = (100 + np.cumsum(rng.normal(0, 1, 600))).round(2)
    # Numbers that each class can use: some take only -1 to 1, or growth.
    ranges = {"MathAcos": 0.01, "MathAsin": 0.01, "MathAtanh": 0.001}
    ranges["CumulativeProduct"] = 0.01
    never, others = set(), set()
    for name, inputs in nodes_of_taflow().items():
        if len(inputs) != 1:
            continue
        found = others
        for bar, count in ((0, 40), (300, 1)):
            state = getattr(taflow, name)(**PARAMETERS.get(name, {}))
            series = np.insert(close * ranges.get(name, 1.0), [bar] * count, NAN)
            seen = [gives_numbers(state.append(x).value) for x in series]
            if not any(seen[bar + count :]):
                found = never
        found.add(name)
    listed = PAGE.split("compares this list with the classes. -->")[1]
    listed, rest = listed.split("The other ")
    assert set(re.findall(r"`(\w+)`", listed)) == never
    assert f"these {len(never)} never gave a number again" in PAGE
    assert rest.startswith(f"{len(others)} gave numbers again")


def test_the_page_says_what_an_indicator_refuses():
    numbers = (NAN, float("inf"), -float("inf"), -1.0, 2.0**63)
    for name, inputs in nodes_of_taflow().items():
        for place, field in enumerate(inputs):
            for value in (*numbers, None, "text"):
                state = getattr(taflow, name)(**PARAMETERS.get(name, {}))
                values = [1.0] * len(inputs)
                values[place] = value
                expected = value not in numbers
                if field.annotation is bool:
                    expected = False
                elif field.name == "timestamp":
                    expected = value != -1.0
                try:
                    state.append(*values)
                except (TypeError, ValueError, OverflowError):
                    assert expected, f"{name} refused {field.name}={value}"
                else:
                    assert not expected, f"{name} took {field.name}={value}"
