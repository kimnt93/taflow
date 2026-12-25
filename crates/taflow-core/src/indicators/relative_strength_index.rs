//! Stateful Relative Strength Index.

use super::input_contract::check_size;
use crate::error::TaResult;
use crate::stream::{invalid_period, StreamingIndicator};

/// Incremental Wilder Relative Strength Index with TA-Lib-compatible warm-up.
#[derive(Debug, Clone)]
pub struct RelativeStrengthIndex {
    period: usize,
    previous_input: Option<f64>,
    changes: usize,
    gain_sum: f64,
    loss_sum: f64,
    average_gain: f64,
    average_loss: f64,
    value: Option<f64>,
}

impl RelativeStrengthIndex {
    /// Creates a state with a smoothing period of at least two changes.
    pub fn new(period: usize) -> TaResult<Self> {
        if period < 2 {
            return Err(invalid_period("timeperiod", period, 2));
        }
        check_size("timeperiod", period)?;
        Ok(Self {
            period,
            previous_input: None,
            changes: 0,
            gain_sum: 0.0,
            loss_sum: 0.0,
            average_gain: 0.0,
            average_loss: 0.0,
            value: None,
        })
    }

    #[inline]
    fn calculate_value(average_gain: f64, average_loss: f64) -> f64 {
        let sum = average_gain + average_loss;
        if sum.abs() < 1.0e-14 {
            0.0
        } else {
            100.0 * (average_gain / sum)
        }
    }
}

impl StreamingIndicator for RelativeStrengthIndex {
    type Output = f64;

    fn append(&mut self, input: f64) -> Option<f64> {
        let previous_input = self.previous_input.replace(input)?;
        let change = input - previous_input;
        let (gain, loss) = if change > 0.0 {
            (change, 0.0)
        } else {
            (0.0, -change)
        };
        self.changes += 1;
        if self.changes < self.period {
            self.gain_sum += gain;
            self.loss_sum += loss;
            return None;
        }
        if self.changes == self.period {
            self.average_gain = (self.gain_sum + gain) / self.period as f64;
            self.average_loss = (self.loss_sum + loss) / self.period as f64;
        } else {
            let period = self.period as f64;
            self.average_gain = (self.average_gain * (period - 1.0) + gain) / period;
            self.average_loss = (self.average_loss * (period - 1.0) + loss) / period;
        }
        self.value = Some(Self::calculate_value(self.average_gain, self.average_loss));
        self.value
    }

    fn value(&self) -> Option<f64> {
        self.value
    }

    fn reset(&mut self) {
        self.previous_input = None;
        self.changes = 0;
        self.gain_sum = 0.0;
        self.loss_sum = 0.0;
        self.average_gain = 0.0;
        self.average_loss = 0.0;
        self.value = None;
    }

    fn extend_slice_into(&mut self, inputs: &[f64], output: &mut Vec<f64>) {
        output.reserve(inputs.len());
        let mut index = 0;
        while index < inputs.len() && self.value.is_none() {
            output.push(self.append(inputs[index]).unwrap_or(f64::NAN));
            index += 1;
        }
        if index == inputs.len() {
            return;
        }

        let period = self.period as f64;
        let period_minus_one = period - 1.0;
        let mut previous_input = self.previous_input.expect("RSI is seeded");
        let mut average_gain = self.average_gain;
        let mut average_loss = self.average_loss;
        let mut latest = self.value.expect("RSI is seeded");

        for &input in &inputs[index..] {
            let change = input - previous_input;
            let (gain, loss) = if change > 0.0 {
                (change, 0.0)
            } else {
                (0.0, -change)
            };
            average_gain = (average_gain * period_minus_one + gain) / period;
            average_loss = (average_loss * period_minus_one + loss) / period;
            latest = Self::calculate_value(average_gain, average_loss);
            output.push(latest);
            previous_input = input;
        }

        self.previous_input = Some(previous_input);
        self.changes += inputs.len() - index;
        self.average_gain = average_gain;
        self.average_loss = average_loss;
        self.value = Some(latest);
    }
}
