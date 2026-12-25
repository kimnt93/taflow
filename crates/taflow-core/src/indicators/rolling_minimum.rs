//! Stateful trailing minimum indicator.

use crate::error::TaResult;

use super::input_contract::check_size;
use crate::stream::rolling_extrema::MonotonicMin;
use crate::stream::{vhgw, StreamingIndicator};

/// Persistent trailing minimum over a fixed number of observations.
#[derive(Debug, Clone)]
pub struct RollingMinimum {
    extrema: MonotonicMin,
    value: Option<f64>,
}

impl RollingMinimum {
    /// Create a rolling minimum state with the supplied positive period.
    pub fn new(period: usize) -> TaResult<Self> {
        check_size("timeperiod", period)?;
        Ok(Self {
            extrema: MonotonicMin::new(period)?,
            value: None,
        })
    }

    /// Append one observation and return the trailing minimum once warm-up completes.
    ///
    /// The minimum is NaN while the window holds a NaN.
    pub fn append(&mut self, input: f64) -> Option<f64> {
        self.value = self.extrema.append_or_nan(input);
        self.value
    }

    /// Return the latest trailing minimum, or `None` during warm-up.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Reset the state without reallocating its bounded deque.
    pub fn reset(&mut self) {
        self.extrema.reset();
        self.value = None;
    }
}

impl StreamingIndicator for RollingMinimum {
    type Output = f64;

    fn append(&mut self, input: f64) -> Option<f64> {
        Self::append(self, input)
    }

    fn value(&self) -> Option<f64> {
        Self::value(self)
    }

    fn reset(&mut self) {
        Self::reset(self);
    }

    fn extend_slice_into(&mut self, inputs: &[f64], output: &mut Vec<f64>) {
        let period = self.extrema.period();
        if self.extrema.count() != 0 || inputs.len() < period {
            output.reserve(inputs.len());
            output.extend(
                inputs
                    .iter()
                    .copied()
                    .map(|input| self.append(input).unwrap_or(f64::NAN)),
            );
            return;
        }
        let start = output.len();
        output.resize(start + inputs.len(), f64::NAN);
        vhgw::sliding_min_into(inputs, period, &mut output[start + period - 1..]);
        self.extrema.rebuild_from_full_run(inputs);
        self.value = output.last().copied();
    }
}
