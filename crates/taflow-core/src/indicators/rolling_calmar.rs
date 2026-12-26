//! Persistent rolling Calmar ratio state.

use super::equity_basis::{largest_drawdown, EquityBasis};
use super::input_contract::check_size;
use crate::error::TaResult;
use crate::stream::operator_states::{validate_period, ContiguousWindow};

#[derive(Debug, Clone)]
pub struct RollingCalmar {
    values: ContiguousWindow,
    timeperiod: usize,
    basis: EquityBasis,
    value: Option<f64>,
}

/// The mean simple return of a bar over the largest fractional drawdown, 0 without
/// a drawdown.
///
/// `None` when an equity is not finite, or one that a return starts from is not
/// above 0.
fn fractional_ratio(window: &[f64]) -> Option<f64> {
    let drawdown = largest_drawdown(window)?;
    let mut sum = 0.0;
    for step in window.windows(2) {
        if step[0] <= 0.0 {
            return None;
        }
        sum += (step[1] - step[0]) / step[0];
    }
    if drawdown > 0.0 {
        Some(sum / (window.len() - 1) as f64 / drawdown)
    } else {
        Some(0.0)
    }
}

impl RollingCalmar {
    pub fn new(timeperiod: usize) -> TaResult<Self> {
        validate_period(timeperiod)?;
        check_size("timeperiod", timeperiod)?;
        Ok(Self {
            values: ContiguousWindow::new(timeperiod),
            timeperiod,
            basis: EquityBasis::default(),
            value: None,
        })
    }

    /// Selects the unit of the ratio, and starts anew.
    #[must_use]
    pub fn with_basis(mut self, basis: EquityBasis) -> Self {
        self.basis = basis;
        self.reset();
        self
    }

    pub fn append(&mut self, input: f64) -> Option<f64> {
        self.values.push(input);
        if self.basis == EquityBasis::Fraction {
            let is_full = self.values.is_full();
            self.value = is_full
                .then(|| fractional_ratio(self.values.window()))
                .flatten();
            return self.value;
        }
        self.value = self.values.is_full().then(|| {
            let window = self.values.window();
            let mut sum = 0.0;
            let mut peak = window[0];
            let mut drawdown: f64 = 0.0;
            for &value in window {
                sum += value;
                peak = peak.max(value);
                drawdown = drawdown.min(if peak != 0.0 { value / peak - 1.0 } else { 0.0 });
            }
            let average = sum / self.timeperiod as f64;
            if drawdown < 0.0 {
                average / -drawdown
            } else {
                0.0
            }
        });
        self.value
    }

    pub fn value(&self) -> Option<f64> {
        self.value
    }

    pub fn reset(&mut self) {
        self.values.clear();
        self.value = None;
    }
}
