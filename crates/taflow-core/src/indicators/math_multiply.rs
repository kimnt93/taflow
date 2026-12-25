//! Persistent pointwise multiplication.

use super::input_contract::check_lengths;
use crate::error::TaResult;

/// Multiply two aligned values without warm-up.
#[derive(Debug, Clone, Default)]
pub struct MathMultiply {
    value: Option<f64>,
}

impl MathMultiply {
    /// Create a fresh multiplication state.
    pub fn new() -> TaResult<Self> {
        Ok(Self::default())
    }

    /// Multiply one aligned pair and return its result.
    pub fn append(&mut self, left: f64, right: f64) -> f64 {
        let value = left * right;
        self.value = Some(value);
        value
    }

    /// Multiply aligned slices into `output`, validating lengths first.
    pub fn extend_slices_into(
        &mut self,
        left: &[f64],
        right: &[f64],
        output: &mut Vec<f64>,
    ) -> TaResult<()> {
        check_lengths(left.len(), [right.len()])?;
        output.reserve(left.len());
        output.extend(
            left.iter()
                .zip(right)
                .map(|(&left, &right)| self.append(left, right)),
        );
        Ok(())
    }

    /// Return the latest product, or `None` before the first pair.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Restore fresh-state behavior without reallocating.
    pub fn reset(&mut self) {
        self.value = None;
    }
}
