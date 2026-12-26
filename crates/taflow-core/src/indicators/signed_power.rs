use super::input_contract::{check_float, Infinities};
use crate::error::TaResult;

/// Persistent pointwise signed-power state.
#[derive(Debug, Clone)]
pub struct SignedPower {
    exponent: f64,
    value: Option<f64>,
}

impl SignedPower {
    /// Creates a state that computes `sign(x) * abs(x)^exponent`.
    ///
    /// Returns an error for a NaN exponent.
    pub fn try_new(exponent: f64) -> TaResult<Self> {
        check_float("exponent", exponent, Infinities::Both)?;
        Ok(Self::with_parameters(exponent))
    }

    /// Create a state that computes `sign(x) * abs(x)^exponent`.
    ///
    /// Prefer [`Self::try_new`]: this lets a NaN exponent through, and every
    /// output is then NaN.
    #[deprecated(since = "0.2.0", note = "use `try_new`, which refuses NaN")]
    pub fn new(exponent: f64) -> Self {
        Self::with_parameters(exponent)
    }

    fn with_parameters(exponent: f64) -> Self {
        Self {
            exponent,
            value: None,
        }
    }

    /// Append one observation and return its signed power.
    pub fn append(&mut self, input: f64) -> f64 {
        let value = if self.exponent == 2.0 {
            input * input.abs()
        } else {
            input.signum() * input.abs().powf(self.exponent)
        };
        self.value = Some(value);
        value
    }

    /// Return the most recently computed value.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Clear the latest value while retaining the configured exponent.
    pub fn reset(&mut self) {
        self.value = None;
    }
}
