"""What every class of `taflow.metrics` promises, through its public methods.

R13: a call that fails leaves the metric, and each metric of a pipeline, as it
was. R14: an equity and the returns of that equity give the same answer.

The classes and their inputs are found here, so a new metric is covered too.
"""

from __future__ import annotations

import copy
import inspect
import itertools
import pickle
import struct
import sys
from collections.abc import Callable, Iterator
from threading import Event, RLock, Thread
from typing import Any

import numpy as np
import pytest
import taflow.metrics
from taflow.metrics import (
    AverageDrawdown,
    AverageWin,
    MetricPipeline,
    SharpeRatio,
    TotalReturn,
)

CLASSES = {
    name: getattr(taflow.metrics, name)
    for name in taflow.metrics.__all__
    if name != "MetricPipeline"
}
POLICIES = ("omit", "raise")
REQUIRED = {"number_of_trials": 5, "annual_sharpe_ratio_variance": 0.5}
CAPITAL = 1_000.0
RETURNS = np.array([0.02, -0.01, 0.03, 0.015, -0.025, 0.01, 0.0, 0.04])
BENCHMARK = np.array([0.01, -0.02, 0.01, 0.02, -0.015, 0.005, 0.01, 0.02])
# Of each kind of input, what no metric takes or what one with "raise" refuses.
BAD = {
    "from_returns": (np.inf, -np.inf, np.nan),
    "from_log_returns": (np.inf, -np.inf, np.nan),
    "from_equity": (np.inf, 0.0, -5.0, np.nan),
    "from_pnl": (np.inf, np.nan),
    "from_trades": (np.inf, np.nan),
    "from_positions": (np.inf, np.nan),
    "from_weights": (np.inf, np.nan),
    "from_risk_contributions": (np.inf, -1.0, np.nan),
    "from_weights_and_covariance": (np.inf, np.nan),
}
PIPELINE_INPUTS = ("from_returns", "from_log_returns", "from_equity", "from_pnl")


def make(name: str, policy: str = "omit") -> Any:
    cls = CLASSES[name]
    names = inspect.signature(cls.__init__).parameters
    required = {key: REQUIRED[key] for key in names if key in REQUIRED}
    return cls(**required, nan_policy=policy)


def inputs_of(cls: type) -> list[str]:
    return [name for name in dir(cls) if name.startswith("from_")]


def names_of(state: Any, method: str) -> list[str]:
    """Return the names of the inputs that one call takes, without options."""
    parameters = inspect.signature(getattr(state, method)).parameters.values()
    return [p.name for p in parameters if p.kind is not p.KEYWORD_ONLY]


def is_paired(state: Any, method: str) -> bool:
    return any(name.startswith("benchmark") for name in names_of(state, method))


def to_domain(method: str, returns: np.ndarray) -> np.ndarray:
    if method == "from_log_returns":
        return np.log1p(returns)
    if method == "from_equity":
        return 100.0 * np.cumprod(1.0 + returns)
    if method == "from_pnl":
        levels = CAPITAL * np.cumprod(np.append(1.0, 1.0 + returns))
        return np.diff(levels)
    if method == "from_trades":
        return returns * 100.0
    if method in ("from_risk_contributions", "from_weights_and_covariance"):
        return np.abs(returns)
    return returns.copy()


def series_of(state: Any, method: str) -> list[np.ndarray]:
    series = [to_domain(method, RETURNS)]
    if is_paired(state, method):
        series.append(to_domain(method, BENCHMARK))
    if method == "from_weights_and_covariance":
        series.append(np.diag(np.arange(1.0, 1.0 + len(RETURNS))))
    return series


def call(state: Any, method: str, series: list[Any]) -> Any:
    """Call one method of the state; a `from_*` gets its capital too."""
    capital = []
    if method.startswith("from_"):
        names = names_of(state, method)
        capital = [CAPITAL for name in names if name.endswith("initial_capital")]
    return getattr(state, method)(*series, *capital)


def to_bits(value: Any) -> Any:
    if isinstance(value, dict):
        return {name: to_bits(item) for name, item in value.items()}
    if isinstance(value, float):
        return "nan" if value != value else struct.pack("<d", value)
    return value


def look(state: Any) -> tuple[Any, ...]:
    return to_bits(state.value), to_bits(state.compute()), len(state)


def refusal(function: Callable[[], Any]) -> tuple[type, str]:
    with pytest.raises((ValueError, TypeError)) as caught:
        function()
    return caught.type, str(caught.value)


def spoiled(series: list[np.ndarray], bad: float) -> list[list[np.ndarray]]:
    """Return the series with the bad value first, in the middle and last."""
    found = []
    for side, place in itertools.product(range(len(series)), (0, 4, -1)):
        copies = [array.copy() for array in series]
        copies[side].flat[place] = bad
        found.append(copies)
    return found


SUBJECTS = [
    pytest.param(name, method, policy, id=f"{name}-{method}-{policy}")
    for name, cls in CLASSES.items()
    for method in inputs_of(cls)
    for policy in POLICIES
]


def test_each_kind_of_input_is_known() -> None:
    found = {method for cls in CLASSES.values() for method in inputs_of(cls)}
    assert found == BAD.keys()
    assert set(inputs_of(MetricPipeline)) == set(PIPELINE_INPUTS)


def bad_calls(state: Any, method: str, policy: str) -> list[tuple[str, list[Any]]]:
    """Return calls that must fail in this domain, each a method and its input."""
    series = series_of(state, method)
    whole_only = method == "from_weights_and_covariance"
    calls: list[tuple[str, list[Any]]] = []
    for bad in BAD[method]:
        if np.isnan(bad) and policy == "omit":
            continue
        for copies in spoiled(series, bad):
            calls.append((method, copies))
            if not whole_only:
                calls.append(("extend", copies))
        if not whole_only:
            calls.append(("append", [bad] * len(series)))
    text = [array.astype(object) for array in series]
    for array in text:
        array.flat[-1] = "no number"
    calls.append((method, text))
    if len(series) == 2:
        calls.append((method, [series[0], series[1][:-1]]))
    if not whole_only:
        calls.append(("extend", text))
        calls.append(("append", ["no number"] * len(series)))
        if len(series) == 2:
            calls.append(("extend", [series[0][:-1], series[1]]))
            calls.append(("append", [series[0][0], "no number"]))
    return calls


@pytest.mark.parametrize(("name", "method", "policy"), SUBJECTS)
def test_a_refused_call_changes_nothing(name: str, method: str, policy: str) -> None:
    series = series_of(make(name), method)

    def fed() -> Any:
        return call(make(name, policy), method, series)

    calls = bad_calls(fed(), method, policy)
    assert calls
    state, twin = fed(), fed()
    for bad_method, bad in calls:
        refusal(lambda: call(state, bad_method, bad))
        assert look(state) == look(twin), (bad_method, bad)
    # Also what does not show yet: the last level, the peak, the capital.
    for one in (state, twin):
        call(one, method, series)
    assert look(state) == look(twin)


@pytest.mark.parametrize(("name", "method", "policy"), SUBJECTS)
def test_a_refused_first_input_leaves_the_domain_open(
    name: str, method: str, policy: str
) -> None:
    state = make(name, policy)
    for bad_method, bad in bad_calls(state, method, policy):
        refusal(lambda: call(state, bad_method, bad))
    assert look(state) == look(make(name, policy))
    for other in inputs_of(CLASSES[name]):
        # A copy is not possible, so each other input has its own state.
        state = make(name, policy)
        for bad_method, bad in bad_calls(state, method, policy)[:4]:
            refusal(lambda: call(state, bad_method, bad))
        call(state, other, series_of(state, other))
        new = make(name, policy)
        call(new, other, series_of(new, other))
        assert look(state) == look(new), other


@pytest.mark.parametrize("policy", POLICIES)
@pytest.mark.parametrize(
    "name", [name for name, cls in CLASSES.items() if hasattr(cls, "from_equity")]
)
def test_constant_growth_has_one_answer(name: str, policy: str) -> None:
    for rate, bars in itertools.product((0.01, -0.01, 0.0003, 0.5, -0.4), (3, 60, 252)):
        returns = [np.full(bars, rate)]
        if is_paired(CLASSES[name], "from_returns"):
            returns.append(np.full(bars, 0.7 * rate))
        levels = [100.0 * np.cumprod(np.append(1.0, 1.0 + r)) for r in returns]
        expected = make(name, policy).from_returns(*returns).compute()
        found = make(name, policy).from_equity(*levels).compute()
        if expected is None or found is None:
            assert found is expected, (rate, bars)
        else:
            assert found == pytest.approx(expected, rel=1e-6, abs=1e-9), (rate, bars)


@pytest.mark.parametrize("policy", POLICIES)
@pytest.mark.parametrize(
    "name", ["SharpeRatio", "DeflatedSharpeRatio", "ProbabilisticSharpeRatio"]
)
def test_constant_growth_has_no_ratio(name: str, policy: str) -> None:
    levels = 100.0 * np.cumprod(np.append(1.0, np.full(60, 1.01)))
    alone = make(name, policy).from_equity(levels)
    assert alone.compute() is None
    assert alone.value is None
    together = MetricPipeline().add("ratio", make(name, policy)).from_equity(levels)
    assert together.compute() == {"ratio": None}


# The pipeline.


def takes(name: str, method: str) -> bool:
    """Tell whether the metric takes the call that a pipeline makes."""
    cls = CLASSES[name]
    if not hasattr(cls, method):
        return False
    state = make(name)
    wanted = names_of(MetricPipeline(), method)
    return len(names_of(state, method)) == len(wanted)


def looks_of(metrics: list[Any]) -> list[tuple[Any, ...]]:
    return [look(metric) for metric in metrics]


def pipeline_of(metrics: list[Any]) -> MetricPipeline:
    pipeline = MetricPipeline()
    for place, metric in enumerate(metrics):
        pipeline.add(f"{place}", metric)
    return pipeline


def assert_open(pipeline: MetricPipeline) -> None:
    """The domain is open: nothing was selected."""
    kind, text = refusal(lambda: pipeline.extend([]))
    assert (kind, text) == (
        ValueError,
        "call a semantic from_* method before append or extend",
    )


@pytest.mark.parametrize("method", PIPELINE_INPUTS)
def test_a_pipeline_asks_every_metric_first(method: str) -> None:
    names = [name for name in CLASSES if takes(name, method)]
    assert len(names) >= 25
    series = series_of(MetricPipeline(), method)
    missing = spoiled(series, np.nan)
    for name in names:
        # Only the last metric refuses a missing value.
        metrics = [*map(make, names), make(name, "raise")]
        pipeline = pipeline_of(metrics)
        new = looks_of(metrics)
        for bad in missing:
            found = refusal(lambda: call(pipeline, method, bad))
            assert found == refusal(lambda: call(make(name, "raise"), method, bad))
            assert looks_of(metrics) == new, name
            assert_open(pipeline)
        call(pipeline, method, series)
        fed = looks_of(metrics)
        assert fed != new
        for bad in missing:
            refusal(lambda: call(pipeline, method, bad))
            refusal(lambda: pipeline.extend(*bad))
        refusal(lambda: pipeline.append(np.nan))
        assert looks_of(metrics) == fed, name
        twin = pipeline_of([*map(make, names), make(name, "raise")])
        call(twin, method, series)
        for one in (pipeline, twin):
            one.extend(*series).append(float(series[0][0]))
        assert look(pipeline) == look(twin), name


@pytest.mark.parametrize("method", PIPELINE_INPUTS)
def test_a_metric_that_takes_no_such_call_stops_the_pipeline(method: str) -> None:
    series = series_of(MetricPipeline(), method)
    others = [name for name in CLASSES if not takes(name, method)]
    assert others
    for name in others:
        metrics = [TotalReturn(), make(name)]
        pipeline = pipeline_of(metrics)
        new = looks_of(metrics)
        kind, _ = refusal(lambda: call(pipeline, method, series))
        assert kind is TypeError, name
        assert looks_of(metrics) == new, name
        assert_open(pipeline)


@pytest.mark.parametrize("name", [name for name in CLASSES if takes(name, "from_returns")])
def test_a_metric_that_was_fed_before_it_was_added(name: str) -> None:
    for other in inputs_of(CLASSES[name]):
        if other == "from_returns":
            continue
        fed = make(name)
        call(fed, other, series_of(fed, other))
        metrics = [TotalReturn(), fed]
        pipeline, before = pipeline_of(metrics), looks_of(metrics)
        found = refusal(lambda: pipeline.from_returns(RETURNS))
        assert found == refusal(lambda: fed.from_returns(RETURNS))
        assert looks_of(metrics) == before
        assert_open(pipeline)


def test_the_capital_of_a_metric_that_was_fed_before() -> None:
    fed = SharpeRatio().from_pnl([-600.0], CAPITAL)
    metrics = [TotalReturn(), fed]
    pipeline, before = pipeline_of(metrics), looks_of(metrics)
    refusal(lambda: pipeline.from_pnl([-300.0, -300.0], CAPITAL))
    assert looks_of(metrics) == before
    refusal(lambda: pipeline.from_pnl([1.0], 2.0 * CAPITAL))
    refusal(lambda: pipeline.from_pnl([1.0], "no number"))
    refusal(lambda: pipeline.from_pnl([1.0], 0.0))
    assert looks_of(metrics) == before
    assert_open(pipeline)
    # What `float` takes is a capital, as it is for a metric.
    assert len(pipeline_of([fed]).from_pnl([-300.0], f"{CAPITAL}")) == 2


@pytest.mark.parametrize("with_written", [False, True])
def test_one_observation_that_a_later_metric_refuses(with_written: bool) -> None:
    metrics = [TotalReturn(), SharpeRatio().from_pnl([-600.0], CAPITAL)]
    if with_written:
        metrics.insert(1, Written())
    pipeline = pipeline_of(metrics).from_pnl([-300.0], CAPITAL)
    before = looks_of(metrics)
    kind, text = refusal(lambda: pipeline.append(-200.0))
    assert kind is ValueError
    assert "position 2: -200" in text
    assert looks_of(metrics) == before
    pipeline.append(-50.0)
    assert [len(metric) for metric in metrics][-1] == 3


def test_the_first_metric_that_refuses_gives_the_error() -> None:
    """In the order in which they were added, as when one after another is fed."""
    returns = [0.01, np.nan, np.inf]
    omits, raises = SharpeRatio(), SharpeRatio(nan_policy="raise")
    _, first = refusal(lambda: pipeline_of([omits, raises]).from_returns(returns))
    assert "position 2" in first
    _, first = refusal(lambda: pipeline_of([raises, omits]).from_returns(returns))
    assert "position 1" in first
    # Its own error comes before that of a metric after it that has no such call.
    kind, _ = refusal(lambda: pipeline_of([omits, AverageWin()]).from_pnl(returns, 1.0))
    assert kind is ValueError
    kind, _ = refusal(lambda: pipeline_of([AverageWin(), omits]).from_pnl(returns, 1.0))
    assert kind is TypeError


def test_one_metric_under_two_names_is_asked_about_both_turns() -> None:
    metric, other = SharpeRatio(), TotalReturn()
    pipeline = pipeline_of([other, metric, metric])
    refusal(lambda: pipeline.from_pnl([-600.0], CAPITAL))
    assert looks_of([other, metric]) == looks_of([TotalReturn(), SharpeRatio()])
    pipeline.from_pnl([-400.0], CAPITAL)
    assert len(metric) == 2
    before = looks_of([other, metric])
    refusal(lambda: pipeline.append(-150.0))
    refusal(lambda: pipeline.extend([-50.0, -60.0]))
    assert looks_of([other, metric]) == before
    pipeline.append(-90.0)
    assert len(metric) == 4


def test_a_pipeline_inside_a_pipeline() -> None:
    raises = SharpeRatio(nan_policy="raise")
    metrics = [TotalReturn(), raises, AverageDrawdown()]
    inner = pipeline_of(metrics[1:2])
    outer = pipeline_of([metrics[0], inner, metrics[2]])
    new = looks_of(metrics)
    refusal(lambda: outer.from_returns([0.01, np.nan]))
    assert looks_of(metrics) == new
    for pipeline in (inner, outer):
        assert_open(pipeline)
    outer.from_returns(RETURNS)
    fed = looks_of(metrics)
    refusal(lambda: outer.extend([0.01, np.nan]))
    refusal(lambda: outer.append(np.nan))
    refusal(lambda: outer.from_returns([0.01, np.nan]))
    assert looks_of(metrics) == fed
    # The one inside has a domain of its own, and a metric without the input.
    inner = pipeline_of([SharpeRatio()]).from_equity([100.0])
    first = TotalReturn()
    kind, text = refusal(lambda: pipeline_of([first, inner]).from_returns(RETURNS))
    assert (kind, text) == (ValueError, "pipeline input domain is already selected")
    inner = pipeline_of([taflow.metrics.Turnover()])
    kind, text = refusal(lambda: pipeline_of([first, inner]).from_returns(RETURNS))
    assert (kind, text) == (TypeError, "Turnover does not accept returns input")
    assert len(first) == 0
    # The metric before it comes first, also with its error.
    pipeline = pipeline_of([first, inner])
    kind, text = refusal(lambda: pipeline.from_returns([np.inf]))
    assert kind is ValueError
    assert "position 0: inf" in text


@pytest.mark.parametrize("wrap", [False, True], ids=["alone", "inside"])
def test_a_metric_that_is_configured_again_is_fed(wrap: bool) -> None:
    """Its `__init__` makes a new state; the pipeline feeds that one."""
    metrics = [SharpeRatio(), TotalReturn()]
    added = [metrics[0], pipeline_of(metrics[1:])] if wrap else metrics
    pipeline = pipeline_of(added)
    metrics[0].__init__(periods_per_year=12.0)
    metrics[1].__init__()
    pipeline.from_returns([0.01, 0.02, 0.03]).append(0.05)
    assert [len(metric) for metric in metrics] == [4, 4]
    expected = SharpeRatio(periods_per_year=12.0).from_returns([0.01, 0.02, 0.03, 0.05])
    assert metrics[0].compute() == expected.compute()
    for metric in metrics:
        metric.__init__()
        metric.from_returns([0.5])
    pipeline.append(0.25)
    assert looks_of(metrics) == [
        look(cls().from_returns([0.5, 0.25])) for cls in (SharpeRatio, TotalReturn)
    ]
    # A state that is new and has no domain refuses, and no metric is fed.
    metrics[1].__init__()
    refusal(lambda: pipeline.append(0.25))
    assert [len(metric) for metric in metrics] == [2, 0]


class Written:
    """A metric that a user wrote: the largest value; it takes no 7 unless told."""

    def __init__(self, sevens: bool = False) -> None:
        self.taken: list[float] = []
        self.sevens = sevens

    def _take(self, values: Any) -> Any:
        if 7.0 in values and not self.sevens:
            raise RuntimeError("no 7")
        self.taken.extend(values)
        return self

    def from_returns(self, returns: Any) -> Any:
        return self._take(returns)

    def from_pnl(self, pnl: Any, initial_capital: float) -> Any:
        assert type(initial_capital) is float
        return self._take(pnl)

    def append(self, value: float) -> Any:
        return self._take([value])

    def extend(self, values: Any) -> Any:
        return self._take(values)

    def compute(self) -> float | None:
        return max(self.taken, default=None)

    @property
    def value(self) -> float | None:
        return self.compute()

    def reset(self) -> Any:
        self.taken.clear()
        return self

    def __len__(self) -> int:
        return len(self.taken)


def test_a_metric_that_a_user_wrote_works_in_a_pipeline() -> None:
    written, sharpe = Written(), SharpeRatio()
    pipeline = pipeline_of([sharpe, written])
    pipeline.from_returns(RETURNS).append(0.01).extend([0.02, 0.03])
    assert pipeline.compute() == {"0": sharpe.compute(), "1": 0.04}
    assert len(pipeline) == len(RETURNS) + 3
    assert len(pipeline.reset()) == 0
    # Without a metric of this package a pipeline can still be copied.
    copied = copy.deepcopy(pipeline_of([Written()]).from_returns(RETURNS))
    assert copied.append(0.5).compute() == {"0": 0.5}


def test_what_holds_for_a_metric_that_a_user_wrote() -> None:
    # No metric of this package refuses after it was fed.
    written, before, after = Written(), TotalReturn(), SharpeRatio(nan_policy="raise")
    pipeline = pipeline_of([before, written, after])
    refusal(lambda: pipeline.from_returns([0.01, np.nan]))
    assert [len(before), len(written), len(after)] == [0, 0, 0]
    assert_open(pipeline)
    # Its own error comes when those before it have taken the input.
    with pytest.raises(RuntimeError, match="no 7"):
        pipeline.from_returns([0.01, 7.0])
    assert [len(before), len(written), len(after)] == [2, 0, 0]
    _, text = refusal(lambda: pipeline.from_pnl([1.0], CAPITAL))
    assert text == "pipeline input domain is already selected"
    # The same call goes on after what was taken.
    pipeline.from_returns([0.02])
    assert [len(before), len(written), len(after)] == [3, 1, 1]
    # When it is the first, nothing has changed.
    written, after = Written(), SharpeRatio()
    pipeline = pipeline_of([written, after])
    with pytest.raises(RuntimeError, match="no 7"):
        pipeline.from_returns([0.01, 7.0])
    assert [len(written), len(after)] == [0, 0]
    assert_open(pipeline)
    # Of two, the first has taken what the second refuses.
    written = [Written(sevens=True), Written()]
    pipeline = pipeline_of([*written, after])
    with pytest.raises(RuntimeError, match="no 7"):
        pipeline.from_returns([0.01, 7.0])
    assert [len(metric) for metric in (*written, after)] == [2, 0, 0]


def test_a_metric_of_the_package_refuses_before_one_that_a_user_wrote() -> None:
    """It is asked, so its error comes first also when it was added last."""
    written, raises = Written(), SharpeRatio(nan_policy="raise")
    pipeline = pipeline_of([written, TotalReturn(), raises])
    kind, text = refusal(lambda: pipeline.from_returns([7.0, np.nan]))
    assert kind is ValueError
    assert "position 1" in text
    pipeline.from_returns([0.01])
    for refused in (lambda: pipeline.append(np.nan), lambda: pipeline.extend([7.0, np.nan])):
        assert refusal(refused)[0] is ValueError
    # Only a 7 that all of the package take gets to the one that takes none.
    with pytest.raises(RuntimeError, match="no 7"):
        pipeline.append(7.0)
    assert [len(written), len(raises)] == [1, 1]


def test_a_subclass_is_a_metric_that_a_user_wrote() -> None:
    class InPercent(SharpeRatio):
        """Takes percent, so what the state refuses is not what it is given."""

        def from_returns(self, returns: Any, *, column: str | None = None) -> Any:
            return super().from_returns(np.asarray(returns) / 100.0)

        def append(self, value: float) -> Any:
            return super().append(value / 100.0)

    percent = np.array([-150.0, 2.0, 3.0])
    refusal(lambda: SharpeRatio().from_returns(percent))
    # A pipeline of one metric asks none, so there is another one beside it.
    pipeline = pipeline_of([InPercent(), Written()])
    refusal(lambda: pipeline.from_returns(percent))
    pipeline.from_returns([-50.0, 2.0, 3.0]).append(-60.0)
    expected = SharpeRatio().from_returns([-0.5, 0.02, 0.03, -0.6]).compute()
    assert pipeline.compute() == {"0": expected, "1": 3.0}
    assert len(pipeline) == 4


def run_side_by_side(calls: list[Callable[[], Any]]) -> list[Exception]:
    """Make each call in a thread of its own, and return what they raised."""
    raised: list[Exception] = []

    def run(one: Callable[[], Any]) -> None:
        try:
            one()
        except Exception as error:  # noqa: BLE001, a thread would only print it
            raised.append(error)

    threads = [Thread(target=run, args=(one,)) for one in calls]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return raised


@pytest.fixture
def threads_take_short_turns() -> Iterator[None]:
    before = sys.getswitchinterval()
    sys.setswitchinterval(1e-5)
    yield
    sys.setswitchinterval(before)


@pytest.mark.parametrize("kind", ["own", "inside", "written"])
@pytest.mark.usefixtures("threads_take_short_turns")
def test_several_threads_append_to_one_pipeline(kind: str) -> None:
    metrics = [SharpeRatio(), AverageDrawdown(), TotalReturn()]
    added = list(metrics)
    if kind == "inside":
        added[1] = pipeline_of(metrics[1:2])
    if kind == "written":
        added.insert(1, Written())
    pipeline = pipeline_of(added).from_returns([0.01, -0.02])

    def append_many() -> None:
        for _ in range(1_500):
            pipeline.append(0.001)

    assert run_side_by_side([append_many] * 4) == []
    assert [len(metric) for metric in added] == [6_002] * len(added)


def test_a_metric_with_a_lock_of_its_own_stops_no_thread() -> None:
    """One thread holds the lock of the metric while another one waits for it."""

    class Guarded(Written):
        def __init__(self) -> None:
            super().__init__()
            self.lock = RLock()
            self.is_held, self.is_wanted = Event(), Event()

        def append(self, value: float) -> Any:
            if value == 0.04:
                self.is_wanted.set()
            with self.lock:
                return super().append(value)

    metric = Guarded()
    metrics = [TotalReturn(), metric]
    pipeline = pipeline_of(metrics).from_returns([0.01, 0.02])

    def with_the_lock() -> None:
        with metric.lock:
            metric.is_held.set()
            metric.is_wanted.wait(5.0)
            pipeline.append(0.03)

    def without_it() -> None:
        metric.is_held.wait(5.0)
        pipeline.append(0.04)

    threads = [Thread(target=run, daemon=True) for run in (with_the_lock, without_it)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(5.0)
    assert not any(thread.is_alive() for thread in threads), "both wait for ever"
    assert [len(one) for one in metrics] == [4, 4]


def test_a_pipeline_of_written_metrics_can_be_copied() -> None:
    pipeline = pipeline_of([Written()]).from_returns(RETURNS)
    for copied in (copy.deepcopy(pipeline), pickle.loads(pickle.dumps(pipeline))):
        assert len(copied.append(0.5)) == len(RETURNS) + 1
    assert len(pipeline) == len(RETURNS)


def test_an_empty_pipeline_takes_anything() -> None:
    pipeline = MetricPipeline().from_pnl([1.0], "no number")
    assert pipeline.append("no number").extend([np.inf]).compute() == {}
