use crate::{primitives::DrawdownState, MetricInputState, MetricResult, NanPolicy};

/// Absolute arithmetic return sum divided by absolute maximum drawdown.
#[derive(Debug, Clone)]
pub struct RecoveryFactor {
    pub(crate) input: MetricInputState,
    drawdown: DrawdownState,
    return_sum: f64,
    return_sum_compensation: f64,
}

impl RecoveryFactor {
    /// Construct an empty state with an explicitly selected semantic input mode.
    pub fn new(nan_policy: NanPolicy) -> MetricResult<Self> {
        Ok(Self {
            input: MetricInputState::unbound(nan_policy),
            drawdown: DrawdownState::new(),
            return_sum: 0.0,
            return_sum_compensation: 0.0,
        })
    }

    /// Append one chronological observation and return the factor to date.
    pub fn append(&mut self, value: f64) -> MetricResult<Option<f64>> {
        if let Some(simple_return) = self.input.append(value)? {
            self.observe(simple_return)?;
        }
        Ok(self.value())
    }

    fn observe(&mut self, simple_return: f64) -> MetricResult<()> {
        self.drawdown.append(simple_return)?;

        // Neumaier summation preserves O(1) state while reducing cancellation
        // error against the oracle's vectorized arithmetic sum.
        let updated_sum = self.return_sum + simple_return;
        if self.return_sum.abs() >= simple_return.abs() {
            self.return_sum_compensation += (self.return_sum - updated_sum) + simple_return;
        } else {
            self.return_sum_compensation += (simple_return - updated_sum) + self.return_sum;
        }
        self.return_sum = updated_sum;
        Ok(())
    }

    /// Append a chronological slice through the same persistent state.
    pub fn extend(&mut self, values: &[f64]) -> MetricResult<Option<f64>> {
        // The converter has a fixed size, so working on a copy is cheap.
        let mut input = self.input.clone();
        input.feed(values, |simple_return| self.observe(simple_return))?;
        self.input = input;
        Ok(self.value())
    }

    /// Return the recovery factor, or `None` while empty or without drawdown.
    pub fn value(&self) -> Option<f64> {
        let maximum_drawdown = self.drawdown.maximum_drawdown()?;
        if maximum_drawdown == 0.0 {
            return None;
        }
        let numerator = (self.return_sum + self.return_sum_compensation).abs();
        let factor = numerator / maximum_drawdown.abs();
        factor.is_finite().then_some(factor)
    }

    /// Return the current result without replaying prior observations.
    pub fn compute(&self) -> Option<f64> {
        self.value()
    }

    /// Restore fresh-state behavior while preserving input configuration.
    pub fn reset(&mut self) {
        self.input.reset();
        self.drawdown.reset();
        self.return_sum = 0.0;
        self.return_sum_compensation = 0.0;
    }

    /// Return the number of usable normalized returns processed.
    pub fn len(&self) -> usize {
        self.input.len()
    }

    /// Return whether no usable normalized returns have been processed.
    pub fn is_empty(&self) -> bool {
        self.input.is_empty()
    }
}

crate::impl_return_metric_lifecycle!(RecoveryFactor);
