import numpy as np
import pytest
from taflow.metrics import MaximumDrawdownDuration, MetricPipeline

def performanceanalytics_duration(returns: np.ndarray) -> int | None:
    usable = returns[~np.isnan(returns)]
    wealth = np.cumprod(1.0 + usable)
    drawdowns = wealth / np.maximum.accumulate(np.r_[1.0, wealth])[1:] - 1.0
    current = maximum = 0
    for drawdown in drawdowns:
        if drawdown < 0:
            current += 1
            maximum = max(maximum, current + 1)
        elif current:
            maximum = max(maximum, current + 1)
            current = 0
    return maximum or None

@pytest.mark.parametrize('returns', [np.array([0.1, -0.1, 0.2]), np.array([-0.1]), np.array([0.1, -0.2, -0.1, 0.5, -0.3]), np.array([0.1, np.nan, -0.2])])
def test_matches_pinned_performanceanalytics_source(returns):
    assert MaximumDrawdownDuration().from_returns(returns).compute() == performanceanalytics_duration(returns)

def test_input_methods_and_lifecycle():
    returns = np.array([0.1, -0.2, 0.05, -0.1])
    equity = 100 * np.cumprod(np.r_[1.0, 1.0 + returns])
    expected = MaximumDrawdownDuration().from_returns(returns).compute()
    assert MaximumDrawdownDuration().from_equity(equity).compute() == expected
    assert MaximumDrawdownDuration().from_log_returns(np.log1p(returns)).compute() == expected
    assert MaximumDrawdownDuration().from_pnl(np.diff(equity), initial_capital=100).compute() == expected
    metric = MaximumDrawdownDuration().from_returns([]).append(returns[0]).extend(returns[1:])
    assert metric.compute() == expected and len(metric) == len(returns)
    assert metric.reset().extend(returns).compute() == expected

def test_validation():
    unbound = MaximumDrawdownDuration()
    with pytest.raises(ValueError):
        unbound.append(0.01)
    assert MaximumDrawdownDuration().from_returns([0.1, 0.2]).compute() is None
    with pytest.raises(ValueError):
        MaximumDrawdownDuration().from_returns([np.inf])

def feed_every_way(equity):
    """Return the duration from each input of one equity, and for each way to feed it."""
    ratios = equity[1:] / equity[:-1]
    pipeline = MetricPipeline().add('duration', MaximumDrawdownDuration()).from_equity(equity)
    ticked = MaximumDrawdownDuration().from_equity(equity[:1])
    for level in equity[1:]:
        ticked.append(level)
    return {
        'equity': MaximumDrawdownDuration().from_equity(equity).compute(),
        'returns': MaximumDrawdownDuration().from_returns(ratios - 1.0).compute(),
        'log returns': MaximumDrawdownDuration().from_log_returns(np.log(ratios)).compute(),
        'pnl': MaximumDrawdownDuration().from_pnl(np.diff(equity), initial_capital=equity[0]).compute(),
        'bar by bar': ticked.compute(),
        'after a reset': ticked.reset().extend(equity).compute(),
        'pipeline': pipeline.compute()['duration'],
    }

@pytest.mark.parametrize(('equity', 'duration'), [
    ([100, 95, 100, 90, 105], 2),
    ([100, 95, 100, 90, 95, 105], 3),
    ([100, 95, 99.99, 90, 105], 4),
    ([100, 101, 102], None),
], ids=['back at the peak', 'the second is longer', 'a tick below the peak', 'no fall'])
def test_a_drawdown_ends_where_the_equity_is_back_at_its_peak(equity, duration):
    results = feed_every_way(np.array(equity, dtype=float))
    assert results == dict.fromkeys(results, duration)
