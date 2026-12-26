"""Named lifecycle pipeline for configured metric instances."""
from __future__ import annotations
from collections.abc import Iterator
from threading import RLock
from typing import Any, Protocol, runtime_checkable
from .._native.metrics import append_metric_observation, check_metric_input
from ._input import as_metric_series

@runtime_checkable
class _Metric(Protocol):

    def append(self, value: float) -> Any:
        ...

    def extend(self, values: Any) -> Any:
        ...

    def compute(self) -> float | int | None:
        ...

    @property
    def value(self) -> float | int | None:
        ...

    def reset(self) -> Any:
        ...

    def __len__(self) -> int:
        ...

def _is_own(metric: Any) -> bool:
    """Tell whether this is a metric class of this package, not a subclass."""
    kind = type(metric)
    return kind is not MetricPipeline and kind.__module__.rpartition('.')[0] == __package__

class _Turn:
    """Let one thread at a time append to a pipeline with a user's metric.

    Such a metric runs Python, so another thread can get in between. A copy of a
    pipeline gets a lock of its own.
    """

    def __init__(self) -> None:
        self._lock = RLock()

    def __enter__(self) -> None:
        self._lock.acquire()

    def __exit__(self, *_: object) -> None:
        self._lock.release()

    def __reduce__(self) -> tuple[type[_Turn], tuple[()]]:
        return (_Turn, ())

class MetricPipeline:
    """Update configured metric instances and return results by custom name.

    Create an empty pipeline, add metrics with ``add``, then select and ingest
    a semantic input domain with an instance ``from_*`` method. Subsequent
    ``append`` and ``extend`` calls use that selected domain. Each metric keeps
    its own configuration and native Rust state; Python only coordinates the
    lifecycle and named results.

    ``append``, ``extend`` and the ``from_*`` methods ask every metric of
    ``taflow.metrics`` before they feed the first one. When one refuses the
    input, its error is raised, no metric has changed, and a first ``from_*``
    leaves the domain open.

    A metric that you wrote, also as a subclass of one of these, cannot be
    asked. It is fed in its turn, once no metric of ``taflow.metrics`` refuses.
    When it raises, the metrics added before it have taken the input and those
    after it have not. Add it first, and let it raise before it changes
    anything, and the whole pipeline takes an input or leaves it.

    Several threads may call ``append`` on one pipeline: each call feeds every
    metric before the next one starts. Do not call ``extend`` or a ``from_*``
    method while another thread uses the pipeline.
    """

    def __init__(self) -> None:
        """Create an empty metric pipeline."""
        self._metrics: dict[str, _Metric] = {}
        # The native state of each metric, or None for one that is not a class of
        # this package or is a pipeline itself.
        self._states: list[Any] = []
        self._has_pipeline = False
        self._turn = _Turn()
        self._input_method: str | None = None

    def add(self, name: str, metric: _Metric) -> 'MetricPipeline':
        """Add one configured metric under a unique non-empty result name."""
        if self._input_method is not None:
            raise ValueError('metrics must be added before pipeline input is selected')
        key = str(name)
        if not key:
            raise ValueError('metric name must not be empty')
        if key in self._metrics:
            raise ValueError(f'metric name already exists: {key}')
        if not isinstance(metric, _Metric):
            raise TypeError('metric must implement the metric lifecycle')
        self._metrics[key] = metric
        self._states.append(metric._state if _is_own(metric) else None)
        self._has_pipeline |= type(metric) is MetricPipeline
        return self

    @property
    def metrics(self) -> tuple[str, ...]:
        """Return caller-provided metric names in insertion order."""
        return tuple(self._metrics)

    def from_returns(self, returns: Any, *, column: str | None=None) -> 'MetricPipeline':
        """Select decimal simple returns and append them to every metric."""
        return self._from('from_returns', returns, column=column)

    def from_log_returns(self, log_returns: Any, *, column: str | None=None) -> 'MetricPipeline':
        """Select log returns and append them to every metric."""
        return self._from('from_log_returns', log_returns, column=column)

    def from_equity(self, equity: Any, *, column: str | None=None) -> 'MetricPipeline':
        """Select positive equity levels and append them to every metric."""
        return self._from('from_equity', equity, column=column)

    def from_pnl(self, pnl: Any, initial_capital: float, *, column: str | None=None) -> 'MetricPipeline':
        """Select period P&L and append it to every compatible metric."""
        return self._from('from_pnl', pnl, initial_capital, column=column)

    def _from(self, method_name: str, values: Any, *capital: Any, column: str | None) -> 'MetricPipeline':
        converted = as_metric_series(values, column=column)
        self._require_domain(method_name)
        if self._metrics:
            capital = tuple(float(amount) for amount in capital)
        self._ask(method_name, converted, *capital)
        for metric in self._metrics.values():
            getattr(metric, method_name)(converted, *capital)
            self._input_method = method_name
        self._input_method = method_name
        return self

    def _ask(self, method_name: str, values: Any, *capital: float) -> None:
        """Raise the error of the first metric that refuses, and feed none."""
        if len(self._metrics) == 1:
            # Alone it takes the input whole or not at all by itself.
            return
        asked: list[Any] = []
        refusal: Exception | None = None
        try:
            for metric in self._own_metrics(method_name):
                asked.append(metric)
        except (TypeError, ValueError) as error:
            # A pipeline inside this one refuses, unless a metric before it does.
            refusal = error
        states = [metric._state for metric in asked]
        place = check_metric_input(states, method_name, values, *capital) if states else None
        if place is not None:
            # The class takes no such call for one series: its own error says so.
            getattr(asked[place], method_name)(values, *capital)
        if refusal is not None:
            raise refusal

    def _own_metrics(self, method_name: str) -> Iterator[Any]:
        """Yield the metrics of this package, also those of a pipeline inside."""
        for metric in self._metrics.values():
            if type(metric) is MetricPipeline:
                metric._require_domain(method_name)
                yield from metric._own_metrics(method_name)
            elif _is_own(metric):
                yield metric

    def _all_states(self) -> Iterator[Any]:
        """Yield the native states, also those of a pipeline inside."""
        for metric, state in zip(self._metrics.values(), self._states):
            if type(metric) is MetricPipeline and metric._input_method is not None:
                yield from metric._all_states()
            else:
                yield state

    def _require_domain(self, method_name: str) -> None:
        """Raise when this pipeline as a whole does not take such a call."""
        if method_name in ('append', 'extend'):
            if self._input_method is None:
                raise ValueError('call a semantic from_* method before append or extend')
            return
        for metric in self._metrics.values():
            if not callable(getattr(metric, method_name, None)):
                domain = 'period P&L' if method_name == 'from_pnl' else method_name.removeprefix('from_').replace('_', ' ')
                raise TypeError(f'{type(metric).__name__} does not accept {domain} input')
        if self._input_method not in (None, method_name):
            raise ValueError('pipeline input domain is already selected')

    def append(self, value: float) -> 'MetricPipeline':
        """Append one observation in the selected domain to every metric."""
        self._require_domain('append')
        if not self._metrics:
            return self
        value = float(value)
        states = list(self._all_states()) if self._has_pipeline else self._states
        if append_metric_observation(states, value):
            return self
        with self._turn:
            self._ask('append', as_metric_series([value]))
            for metric in self._metrics.values():
                metric.append(value)
        return self

    def extend(self, values: Any, *, column: str | None=None) -> 'MetricPipeline':
        """Append observations in the selected domain to every metric."""
        self._require_domain('extend')
        converted = as_metric_series(values, column=column)
        self._ask('extend', converted)
        for metric in self._metrics.values():
            metric.extend(converted)
        return self

    @property
    def value(self) -> dict[str, float | int | None]:
        """Return current metric values under caller-provided names."""
        return {name: metric.value for name, metric in self._metrics.items()}

    def compute(self) -> dict[str, float | int | None]:
        """Compute current metric values under caller-provided names."""
        return {name: metric.compute() for name, metric in self._metrics.items()}

    def reset(self) -> 'MetricPipeline':
        """Reset every metric while preserving names, configuration, and domain."""
        for metric in self._metrics.values():
            metric.reset()
        return self

    def __len__(self) -> int:
        """Return the common native metric length, or zero when empty."""
        lengths = {len(metric) for metric in self._metrics.values()}
        if not lengths:
            return 0
        if len(lengths) != 1:
            raise RuntimeError('pipeline metrics have inconsistent lengths')
        return lengths.pop()
__all__ = ['MetricPipeline']
