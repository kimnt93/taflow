//! Incremental Weighted Moving Average (WMA).

use crate::error::TaResult;

use super::input_contract::check_size;
use crate::stream::{StreamingIndicator, Window};

/// Compute the weighted moving average result for the supplied aligned series.
///
/// # Parameters
///
/// * `input` - Input series or configuration value.
/// * `timeperiod` - Input series or configuration value.
///
/// # Returns
///
/// An aligned result with TA-Lib-compatible validation and warm-up values.
/// Stateful weighted moving average with O(1) updates.
#[derive(Debug, Clone)]
/// Persistent Rust state or aligned output type for `WeightedMovingAverage`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct WeightedMovingAverage {
    period: usize,
    divider: f64,
    window: Window,
    sum: f64,
    weighted_sum: f64,
    value: Option<f64>,
}

impl WeightedMovingAverage {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new(period: usize) -> TaResult<Self> {
        check_size("timeperiod", period)?;
        let window = Window::new(period)?;
        let period_f = period as f64;
        Ok(Self {
            period,
            divider: period_f * (period_f + 1.0) / 2.0,
            window,
            sum: 0.0,
            weighted_sum: 0.0,
            value: None,
        })
    }
}

impl StreamingIndicator for WeightedMovingAverage {
    type Output = f64;

    /// Append a slice with the O(1) TA-Lib weighted-sum recurrence.
    ///
    /// A bounded scalar prologue displaces any prior window. The steady loop
    /// then reads evictions from the input slice and rebuilds the ring once,
    /// preserving scalar arithmetic order and exact continuation state.
    fn extend_slice_into(&mut self, inputs: &[f64], output: &mut Vec<f64>) {
        let n = inputs.len();
        if n == 0 {
            return;
        }
        let period = self.period;
        output.reserve(n);

        let prologue = n.min(period);
        for &input in &inputs[..prologue] {
            output.push(self.append(input).unwrap_or(f64::NAN));
        }
        if n <= period {
            return;
        }

        let period_f = period as f64;
        let mut sum = self.sum;
        let mut weighted_sum = self.weighted_sum;
        let mut value = self.value;
        for index in period..n {
            let previous_sum = sum;
            weighted_sum += period_f * inputs[index] - previous_sum;
            sum += inputs[index] - inputs[index - period];
            let current = weighted_sum / self.divider;
            output.push(current);
            value = Some(current);
        }

        self.window.clear();
        for &input in &inputs[n - period..] {
            self.window.push(input);
        }
        self.sum = sum;
        self.weighted_sum = weighted_sum;
        self.value = value;
    }

    fn append(&mut self, input: f64) -> Option<f64> {
        if self.window.is_full() {
            let previous_sum = self.sum;
            let old = self
                .window
                .push(input)
                .expect("a full window evicts one value");
            self.weighted_sum += self.period as f64 * input - previous_sum;
            self.sum += input - old;
        } else {
            let weight = self.window.len() + 1;
            self.window.push(input);
            self.sum += input;
            self.weighted_sum += input * weight as f64;
        }
        self.value = self
            .window
            .is_full()
            .then(|| self.weighted_sum / self.divider);
        self.value
    }

    fn value(&self) -> Option<f64> {
        self.value
    }

    fn reset(&mut self) {
        self.window.clear();
        self.sum = 0.0;
        self.weighted_sum = 0.0;
        self.value = None;
    }
}
