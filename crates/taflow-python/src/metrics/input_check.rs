//! Lets the metrics of a Python pipeline take an input together or not at all.

use pyo3::{exceptions::PyValueError, types::PyList};
use taflow_metrics::{InputCheck, MetricInputKind, MetricResult};

use super::*;
use crate::conversion::AlignedArray1;

#[derive(Clone, Copy)]
enum Call<'a> {
    /// Ask whether the values are taken. `kind` is `None` for `extend`.
    Check {
        kind: Option<MetricInputKind>,
        values: &'a [f64],
    },
    /// Feed one value.
    Append(f64),
}

/// Make the call on a native state. `None`: its class takes no such call.
fn reach(state: &Bound<'_, PyAny>, call: Call<'_>) -> PyResult<Option<MetricResult<()>>> {
    macro_rules! reach_the_class {
        ($($class:path),+ $(,)?) => {
            $(if state.is_exact_instance_of::<$class>() {
                let metric = state.cast::<$class>()?;
                return Ok(Some(match call {
                    Call::Check { kind, values } => {
                        let inner = &metric.try_borrow()?.inner;
                        state.py().detach(|| inner.check_input(kind, values))
                    }
                    Call::Append(value) => metric.try_borrow_mut()?.inner.append(value).map(|_| ()),
                }));
            })+
        };
    }
    reach_the_class!(
        sharpe_ratio::SharpeRatio,
        annualized_return::AnnualizedReturn,
        annualized_volatility::AnnualizedVolatility,
        average_drawdown::AverageDrawdown,
        calmar_ratio::CalmarRatio,
        conditional_drawdown_at_risk::ConditionalDrawdownAtRisk,
        deflated_sharpe_ratio::DeflatedSharpeRatio,
        downside_deviation::DownsideDeviation,
        entropic_value_at_risk::EntropicValueAtRisk,
        gain_to_pain_ratio::GainToPainRatio,
        historical_expected_shortfall::HistoricalExpectedShortfall,
        historical_value_at_risk::HistoricalValueAtRisk,
        maximum_drawdown::MaximumDrawdown,
        maximum_drawdown_duration::MaximumDrawdownDuration,
        modified_sharpe_ratio::ModifiedSharpeRatio,
        omega_ratio::OmegaRatio,
        pain_index::PainIndex,
        pain_ratio::PainRatio,
        parametric_expected_shortfall::ParametricExpectedShortfall,
        parametric_value_at_risk::ParametricValueAtRisk,
        probabilistic_sharpe_ratio::ProbabilisticSharpeRatio,
        recovery_factor::RecoveryFactor,
        sortino_ratio::SortinoRatio,
        stability_of_time_series::StabilityOfTimeSeries,
        tail_ratio::TailRatio,
        total_return::TotalReturn,
        ulcer_index::UlcerIndex,
        ulcer_performance_index::UlcerPerformanceIndex,
    );
    // The other metrics of one series take returns, and their P&L has no
    // initial capital.
    if let Call::Check { kind, .. } = call {
        if !matches!(kind, None | Some(MetricInputKind::Returns)) {
            return Ok(None);
        }
    }
    reach_the_class!(
        average_loss::AverageLoss,
        average_win::AverageWin,
        breakeven_rate::BreakevenRate,
        common_sense_ratio::CommonSenseRatio,
        composite_profitability_consistency_index::CompositeProfitabilityConsistencyIndex,
        exposure::Exposure,
        kelly_criterion::KellyCriterion,
        longest_losing_streak::LongestLosingStreak,
        longest_winning_streak::LongestWinningStreak,
        payoff_ratio::PayoffRatio,
        profit_factor::ProfitFactor,
        win_rate::WinRate,
    );
    Ok(None)
}

/// Ask the states in their order, and raise the error of the first refusal.
///
/// Returns the place of the first state whose class takes no such call.
fn check_all(
    states: &Bound<'_, PyList>,
    kind: Option<MetricInputKind>,
    values: &[f64],
) -> PyResult<Option<usize>> {
    let mut seen = Vec::with_capacity(states.len());
    for (place, state) in states.iter().enumerate() {
        // A metric that was added twice is fed twice, so it is asked about both.
        seen.push(state.as_ptr());
        let turn = seen.iter().filter(|&&one| one == state.as_ptr()).count();
        let repeated = (turn > 1).then(|| values.repeat(turn));
        let values = repeated.as_deref().unwrap_or(values);
        match reach(&state, Call::Check { kind, values })? {
            Some(answer) => answer.map_err(value_error)?,
            None => return Ok(Some(place)),
        }
    }
    Ok(None)
}

fn value_error(error: impl ToString) -> PyErr {
    PyValueError::new_err(error.to_string())
}

/// Ask native metric states whether they take a whole input, and feed none.
///
/// `method` is the method that the pipeline is about to call. The answer is the
/// place of the first state whose class takes no such call.
#[pyfunction]
#[pyo3(signature = (states, method, values, initial_capital=None))]
pub(super) fn check_metric_input(
    states: &Bound<'_, PyList>,
    method: &str,
    values: AlignedArray1<'_, f64>,
    initial_capital: Option<f64>,
) -> PyResult<Option<usize>> {
    let kind = match (method, initial_capital) {
        ("append" | "extend", None) => None,
        ("from_returns", None) => Some(MetricInputKind::Returns),
        ("from_log_returns", None) => Some(MetricInputKind::LogReturns),
        ("from_equity", None) => Some(MetricInputKind::Equity),
        ("from_pnl", Some(initial_capital)) => Some(MetricInputKind::PeriodPnl { initial_capital }),
        _ => return Err(value_error("a pipeline has no such input")),
    };
    check_all(states, kind, values.as_slice()?)
}

/// Feed one value to native metric states, all of them or none.
///
/// Returns false, and feeds none, when one of them is no such state.
#[pyfunction]
pub(super) fn append_metric_observation(states: &Bound<'_, PyList>, value: f64) -> PyResult<bool> {
    if check_all(states, None, &[value])?.is_some() {
        return Ok(false);
    }
    for state in states {
        if let Some(answer) = reach(&state, Call::Append(value))? {
            answer.map_err(value_error)?;
        }
    }
    Ok(true)
}
