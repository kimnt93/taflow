use super::input_contract::check_size;
use crate::error::TaResult;
use crate::stream::operator_states::*;

pub struct GarmanKlassYangZhang {
    mean: RollingMean,
    timeperiod: usize,
    /// The last terms that are all 0.
    zeros: usize,
    previous_close: Option<f64>,
    value: Option<f64>,
}

impl GarmanKlassYangZhang {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new(timeperiod: usize) -> TaResult<Self> {
        check_size("timeperiod", timeperiod)?;
        Ok(Self {
            mean: RollingMean::new(timeperiod)?,
            timeperiod,
            zeros: 0,
            previous_close: None,
            value: None,
        })
    }

    /// Computes or updates `append` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn append(&mut self, open: f64, high: f64, low: f64, close: f64) -> Option<f64> {
        if let Some(previous_close) = self.previous_close.replace(close) {
            let term =
                if open > 0.0 && high > 0.0 && low > 0.0 && close > 0.0 && previous_close > 0.0 {
                    let gk = 0.5 * (high / low).ln().powi(2)
                        - (2.0 * 2.0f64.ln() - 1.0) * (close / open).ln().powi(2);
                    let overnight = (open / previous_close).ln().powi(2);
                    gk + overnight
                } else {
                    0.0
                };
            self.zeros = if term == 0.0 { self.zeros + 1 } else { 0 };
            // The sliding sum of a market that stands still ends beside 0, also below it.
            let is_still = self.zeros >= self.timeperiod;
            let mean = self.mean.append(term);
            let mean = mean.map(|mean| if is_still { 0.0 } else { mean });
            self.value = mean.map(|mean| mean.sqrt() * 252.0_f64.sqrt() * 100.0);
        }
        self.value
    }

    /// Computes or updates `value` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Reset the persistent state and clear the latest value.
    pub fn reset(&mut self) {
        self.mean.reset();
        self.zeros = 0;
        self.previous_close = None;
        self.value = None;
    }
}
