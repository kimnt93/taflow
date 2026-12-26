use crate::primitives::{DrawdownState, PeakReturn, PeakTolerance};
use crate::{MetricInputState, MetricResult, NanPolicy};

/// Mean trough magnitude across distinct drawdown episodes.
#[derive(Debug, Clone)]
pub struct AverageDrawdown {
    pub(crate) input: MetricInputState,
    drawdown: DrawdownState,
    completed_depth_sum: f64,
    completed_episode_count: usize,
    current_episode_depth: Option<f64>,
    peak_return: PeakReturn,
}

impl AverageDrawdown {
    /// Construct an empty state with an explicitly selected semantic input mode.
    pub fn new(nan_policy: NanPolicy) -> MetricResult<Self> {
        Ok(Self {
            input: MetricInputState::unbound(nan_policy),
            drawdown: DrawdownState::new(),
            completed_depth_sum: 0.0,
            completed_episode_count: 0,
            current_episode_depth: None,
            peak_return: PeakReturn::new(PeakTolerance::default()),
        })
    }

    /// Selects when an equity counts as back at its peak, and starts anew.
    ///
    /// With [`PeakTolerance::Zero`] an equity that returns to its peak can stay
    /// below it by the rounding of its returns, and two episodes become one.
    #[must_use]
    pub fn with_peak_tolerance(mut self, tolerance: PeakTolerance) -> Self {
        self.peak_return = PeakReturn::new(tolerance);
        self.reset();
        self
    }

    /// Append one chronological observation and return the current average.
    pub fn append(&mut self, value: f64) -> MetricResult<Option<f64>> {
        if let Some(simple_return) = self.input.append(value)? {
            self.observe(simple_return)?;
        }
        Ok(self.value())
    }

    // The compiler would call it at each bar of `extend`, 5 to 20% slower.
    #[inline(always)]
    fn observe(&mut self, simple_return: f64) -> MetricResult<()> {
        self.drawdown.append(simple_return)?;
        let current_drawdown = self.peak_return.drawdown(simple_return, &self.drawdown);
        if current_drawdown < 0.0 {
            self.current_episode_depth = Some(
                self.current_episode_depth
                    .map_or(current_drawdown, |depth| depth.min(current_drawdown)),
            );
        } else if let Some(depth) = self.current_episode_depth.take() {
            self.completed_depth_sum += depth.abs();
            self.completed_episode_count += 1;
        }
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

    /// Return the mean positive trough magnitude across observed episodes.
    ///
    /// A current unrecovered episode participates alongside completed episodes.
    /// A non-empty path without a negative drawdown returns zero; an empty path
    /// returns `None`.
    pub fn value(&self) -> Option<f64> {
        if self.input.is_empty() {
            return None;
        }
        if let Some(depth) = self.current_episode_depth {
            return Some(
                (self.completed_depth_sum + depth.abs())
                    / (self.completed_episode_count + 1) as f64,
            );
        }
        if self.completed_episode_count == 0 {
            Some(0.0)
        } else {
            Some(self.completed_depth_sum / self.completed_episode_count as f64)
        }
    }

    /// Return the current result without replaying prior observations.
    pub fn compute(&self) -> Option<f64> {
        self.value()
    }

    /// Restore fresh-state behavior while preserving input configuration.
    pub fn reset(&mut self) {
        self.input.reset();
        self.drawdown.reset();
        self.completed_depth_sum = 0.0;
        self.completed_episode_count = 0;
        self.current_episode_depth = None;
        self.peak_return.reset();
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

crate::impl_return_metric_lifecycle!(AverageDrawdown);
