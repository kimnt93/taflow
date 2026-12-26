use crate::primitives::{PeakReturn, PeakTolerance};
use crate::{MetricInputState, MetricResult, NanPolicy};

/// Longest drawdown episode length in usable observations.
///
/// An episode ends where the equity is back at its peak, also when the rounding of
/// the returns keeps it a last digit below ([`PeakTolerance::Rounding`]). So a real
/// loss counts only above about 7e-16 of the equity for each return since the peak
/// that is not 0, and above more after a fall of nearly everything.
#[derive(Debug, Clone)]
pub struct MaximumDrawdownDuration {
    pub(crate) input: MetricInputState,
    wealth: f64,
    peak_return: PeakReturn,
    underwater_observations: usize,
    maximum_duration: usize,
}

impl MaximumDrawdownDuration {
    /// Construct an empty path-duration state.
    pub fn new(nan_policy: NanPolicy) -> MetricResult<Self> {
        Ok(Self {
            input: MetricInputState::unbound(nan_policy),
            wealth: 1.0,
            peak_return: PeakReturn::new(PeakTolerance::Rounding),
            underwater_observations: 0,
            maximum_duration: 0,
        })
    }

    /// Append one chronological observation and return the longest episode length.
    pub fn append(&mut self, value: f64) -> MetricResult<Option<usize>> {
        if let Some(simple_return) = self.input.append(value)? {
            self.observe(simple_return)?;
        }
        Ok(self.value())
    }

    // The compiler would call it at each bar of `extend`.
    #[inline(always)]
    fn observe(&mut self, simple_return: f64) -> MetricResult<()> {
        self.wealth *= 1.0 + simple_return;
        if self.peak_return.is_below(simple_return, self.wealth) {
            self.underwater_observations += 1;
            self.maximum_duration = self.maximum_duration.max(self.underwater_observations + 1);
        } else if self.underwater_observations != 0 {
            self.maximum_duration = self.maximum_duration.max(self.underwater_observations + 1);
            self.underwater_observations = 0;
        }
        Ok(())
    }

    /// Append a chronological slice through the same state.
    pub fn extend(&mut self, values: &[f64]) -> MetricResult<Option<usize>> {
        // The converter has a fixed size, so working on a copy is cheap.
        let mut input = self.input.clone();
        input.feed(values, |simple_return| self.observe(simple_return))?;
        self.input = input;
        Ok(self.value())
    }

    /// Return the longest negative drawdown run including its peak boundary.
    pub fn value(&self) -> Option<usize> {
        (self.maximum_duration != 0).then_some(self.maximum_duration)
    }
    /// Return the current result without replaying input.
    pub fn compute(&self) -> Option<usize> {
        self.value()
    }
    /// Restore fresh-state behavior while preserving input configuration.
    pub fn reset(&mut self) {
        self.input.reset();
        self.wealth = 1.0;
        self.peak_return.reset();
        self.underwater_observations = 0;
        self.maximum_duration = 0;
    }
    /// Return the number of usable normalized returns processed.
    pub fn len(&self) -> usize {
        self.input.len()
    }
    /// Return whether no usable returns have been processed.
    pub fn is_empty(&self) -> bool {
        self.input.is_empty()
    }
}

crate::impl_return_metric_lifecycle!(MaximumDrawdownDuration);
