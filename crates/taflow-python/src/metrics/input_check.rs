//! Lets the metrics of a Python pipeline take an input together or not at all.

use pyo3::{exceptions::PyValueError, types::PyList};
use taflow_metrics::{InputCheck, InputGate, MetricInputKind, MetricResult};

use super::*;
use crate::conversion::AlignedArray1;

/// What to do with a native state.
#[derive(Clone, Copy)]
enum Call {
    /// Copy what decides which input it takes.
    Gate,
    /// Ask whether it takes one value.
    Check(f64),
    /// Feed one value.
    Append(f64),
}

enum Answer {
    Gate(InputGate),
    Value(MetricResult<()>),
}

/// Make the call on a native state. `None`: its class takes no such call.
///
/// No other thread gets in during a call: it keeps the interpreter.
fn reach(
    state: &Bound<'_, PyAny>,
    call: Call,
    kind: Option<MetricInputKind>,
) -> PyResult<Option<Answer>> {
    macro_rules! reach_the_class {
        ($($class:path),+ $(,)?) => {
            $(if state.is_exact_instance_of::<$class>() {
                // Refused while another thread feeds the state, also when it is
                // only asked: a state that takes a value can then be fed too.
                let inner = &mut state.cast::<$class>()?.try_borrow_mut()?.inner;
                return Ok(Some(match call {
                    Call::Gate => Answer::Gate(inner.gate()),
                    Call::Check(value) => Answer::Value(inner.check_value(value)),
                    Call::Append(value) => Answer::Value(inner.append(value).map(|_| ())),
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
    if !matches!(kind, None | Some(MetricInputKind::Returns)) {
        return Ok(None);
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

/// How often a state came up to its place. A metric that was added twice is
/// fed twice, so it is asked about both turns.
fn turn(seen: &mut Vec<*mut pyo3::ffi::PyObject>, state: &Bound<'_, PyAny>) -> usize {
    seen.push(state.as_ptr());
    seen.iter().filter(|&&one| one == state.as_ptr()).count()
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
    let values = values.as_slice()?;
    let mut seen = Vec::with_capacity(states.len());
    let mut gates = Vec::with_capacity(states.len());
    let mut turns = Vec::with_capacity(states.len());
    let mut unasked = None;
    for (place, state) in states.iter().enumerate() {
        let Some(Answer::Gate(gate)) = reach(&state, Call::Gate, kind)? else {
            unasked = Some(place);
            break;
        };
        gates.push(gate);
        turns.push(turn(&mut seen, &state));
    }
    // The gates are copies, so another thread can use the states meanwhile.
    states
        .py()
        .detach(|| {
            if turns.iter().all(|&turn| turn == 1) {
                return InputGate::check_all(gates, kind, values);
            }
            gates
                .iter()
                .zip(turns)
                .try_for_each(|(gate, turn)| gate.check(kind, &values.repeat(turn)))
        })
        .map_err(value_error)?;
    Ok(unasked)
}

/// Feed one value to native metric states, all of them or none.
///
/// Returns false, and feeds none, when one of them is no such state. No other
/// thread gets in between the first question and the last state that is fed.
#[pyfunction]
pub(super) fn append_metric_observation(states: &Bound<'_, PyList>, value: f64) -> PyResult<bool> {
    let mut seen = Vec::with_capacity(states.len());
    for state in states {
        let answer = match turn(&mut seen, &state) {
            1 => reach(&state, Call::Check(value), None)?,
            turn => reach(&state, Call::Gate, None)?.map(|answer| match answer {
                Answer::Gate(gate) => Answer::Value(gate.check(None, &vec![value; turn])),
                other => other,
            }),
        };
        match answer {
            Some(Answer::Value(taken)) => taken.map_err(value_error)?,
            _ => return Ok(false),
        }
    }
    for state in states {
        if let Some(Answer::Value(taken)) = reach(&state, Call::Append(value), None)? {
            taken.map_err(value_error)?;
        }
    }
    Ok(true)
}
