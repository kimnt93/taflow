use crate::{MetricInputState, MetricResult, NanPolicy};

/// Longest consecutive run of strictly positive observations.
#[derive(Debug, Clone)]
pub struct LongestWinningStreak {
    pub(crate) input: MetricInputState,
    current_streak: usize,
    longest_streak: usize,
}

impl LongestWinningStreak {
    /// Construct an empty state for returns, raw period P&L, or closed trades.
    pub fn new(nan_policy: NanPolicy) -> MetricResult<Self> {
        Ok(Self {
            input: MetricInputState::unbound(nan_policy),
            current_streak: 0,
            longest_streak: 0,
        })
    }

    /// Append one observation and return the longest winning streak to date.
    pub fn append(&mut self, value: f64) -> MetricResult<Option<f64>> {
        if let Some(observation) = self.input.append(value)? {
            self.observe(observation);
        }
        Ok(self.value())
    }

    fn observe(&mut self, observation: f64) {
        if observation > 0.0 {
            self.current_streak += 1;
            self.longest_streak = self.longest_streak.max(self.current_streak);
        } else {
            self.current_streak = 0;
        }
    }

    /// Append a chronological slice through the same persistent state.
    pub fn extend(&mut self, values: &[f64]) -> MetricResult<Option<f64>> {
        // The converter has a fixed size, so working on a copy is cheap.
        let mut input = self.input.clone();
        input.feed(values, |observation| {
            self.observe(observation);
            Ok(())
        })?;
        self.input = input;
        Ok(self.value())
    }

    /// Return the longest run length, or `None` when no observation exists.
    pub fn value(&self) -> Option<f64> {
        (!self.input.is_empty()).then_some(self.longest_streak as f64)
    }

    /// Return the current result without replaying prior observations.
    pub fn compute(&self) -> Option<f64> {
        self.value()
    }

    /// Restore fresh-state behavior while preserving input configuration.
    pub fn reset(&mut self) {
        self.input.reset();
        self.current_streak = 0;
        self.longest_streak = 0;
    }

    /// Return the number of usable observations processed.
    pub fn len(&self) -> usize {
        self.input.len()
    }

    /// Return whether no usable observations have been processed.
    pub fn is_empty(&self) -> bool {
        self.input.is_empty()
    }
}

crate::impl_observation_metric_lifecycle!(LongestWinningStreak);
