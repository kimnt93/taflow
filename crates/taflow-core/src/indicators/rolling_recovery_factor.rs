use super::equity_basis::{largest_drawdown, EquityBasis};
use super::input_contract::check_size;
use crate::error::TaResult;
use crate::indicators::rolling_statistic_helpers::RollingValues;
use crate::stream::StreamingIndicator;

/// Rolling net equity change divided by maximum fractional drawdown.
#[derive(Debug, Clone)]
pub struct RollingRecoveryFactor {
    values: RollingValues,
    basis: EquityBasis,
    value: Option<f64>,
}
impl RollingRecoveryFactor {
    /// Creates the rolling variant with a positive period.
    pub fn new(timeperiod: usize) -> TaResult<Self> {
        check_size("timeperiod", timeperiod)?;
        Ok(Self {
            values: RollingValues::new(timeperiod)?,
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

    /// The return over the window over the largest fractional drawdown, 0 without
    /// a drawdown; `None` when the window has no fractional drawdown.
    fn fractional_factor(&self) -> Option<f64> {
        let window = self.values.window();
        let drawdown = largest_drawdown(window)?;
        let (first, last) = (window.front()?, window.back()?);
        if drawdown > 0.0 {
            Some((last - first) / first / drawdown)
        } else {
            Some(0.0)
        }
    }

    /// Appends one equity value and returns the latest warm recovery factor.
    pub fn append(&mut self, input: f64) -> Option<f64> {
        self.values.push(input);
        if self.basis == EquityBasis::Fraction {
            let is_full = self.values.is_full();
            self.value = is_full.then(|| self.fractional_factor()).flatten();
            return self.value;
        }
        self.value = self.values.is_full().then(|| {
            let first = *self.values.iter().next().unwrap();
            let last = *self.values.iter().last().unwrap();
            let mut peak = first;
            let mut drawdown: f64 = 0.0;
            for &v in self.values.iter() {
                peak = peak.max(v);
                if peak != 0.0 {
                    drawdown = drawdown.max((peak - v) / peak);
                }
            }
            if drawdown > 0.0 {
                (last - first) / drawdown
            } else {
                0.0
            }
        });
        self.value
    }
    /// Returns the latest factor, or `None` during warm-up.
    pub fn value(&self) -> Option<f64> {
        self.value
    }
    /// Clears the rolling equity window and latest factor.
    pub fn reset(&mut self) {
        self.values.clear();
        self.value = None;
    }
}
impl StreamingIndicator for RollingRecoveryFactor {
    type Output = f64;
    fn append(&mut self, x: f64) -> Option<f64> {
        Self::append(self, x)
    }
    fn value(&self) -> Option<f64> {
        Self::value(self)
    }
    fn reset(&mut self) {
        Self::reset(self);
    }
}
