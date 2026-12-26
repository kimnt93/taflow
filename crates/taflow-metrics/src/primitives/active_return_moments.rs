use super::OnlineMoments;
use crate::{MetricInputKind, MetricInputState, PairedMetricInputState};

/// Moments of the returns of one side less those of the other, and what tells
/// whether their deviation is only rounding.
///
/// The returns themselves may move while their difference stands still, so each
/// pair has the error of its own two returns.
#[derive(Debug, Clone)]
pub(crate) struct ActiveReturnMoments {
    moments: OnlineMoments,
    /// The excesses that lie within the error of every pair so far, for each
    /// two of the `errors` that can count: `primary + 2 * benchmark`.
    common: [[f64; 2]; 4],
    /// For P&L: the capital of each side before every bar so far, added up,
    /// over the one it has now.
    falls: [f64; 2],
}

impl Default for ActiveReturnMoments {
    fn default() -> Self {
        Self {
            moments: OnlineMoments::new(),
            common: [[f64::NEG_INFINITY, f64::INFINITY]; 4],
            falls: [1.0; 2],
        }
    }
}

impl ActiveReturnMoments {
    /// Append the returns of one pair of values of this kind.
    pub(crate) fn append(&mut self, kind: MetricInputKind, primary: f64, benchmark: f64) {
        let difference = primary - benchmark;
        self.moments.append(difference);
        // The last error is the largest one, so its excesses are the last to go.
        if !MetricInputState::is_left(self.common[3]) {
            return;
        }
        match kind {
            MetricInputKind::Equity => {
                let [_, primary_error] = MetricInputState::errors(primary, 0.0);
                let [_, benchmark_error] = MetricInputState::errors(benchmark, 0.0);
                let error = primary_error + benchmark_error;
                MetricInputState::narrow(&mut self.common[3], difference, error);
            }
            MetricInputKind::PeriodPnl { .. } => {
                let primary_errors = MetricInputState::errors(primary, self.falls[0]);
                let benchmark_errors = MetricInputState::errors(benchmark, self.falls[1]);
                for (place, common) in self.common.iter_mut().enumerate() {
                    let error = primary_errors[place % 2] + benchmark_errors[place / 2];
                    MetricInputState::narrow(common, difference, error);
                }
                self.falls[0] = 1.0 + self.falls[0] / (1.0 + primary);
                self.falls[1] = 1.0 + self.falls[1] / (1.0 + benchmark);
            }
            // Returns as given have no error, so no two that differ are one.
            _ => MetricInputState::narrow(&mut self.common[3], difference, 0.0),
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn mean(&self) -> Option<f64> {
        self.moments.mean()
    }

    /// Sample deviation, and zero when it is only what the conversion of
    /// `input` to returns has rounded: when one excess lies within the error of
    /// every pair.
    pub(crate) fn standard_deviation(&self, input: &PairedMetricInputState) -> Option<f64> {
        let variance = self.moments.variance(1)?;
        let place = input.primary().error_in_use() + 2 * input.benchmark().error_in_use();
        // A sum that overflowed says nothing.
        if MetricInputState::is_left(self.common[place]) && variance.is_finite() {
            return Some(0.0);
        }
        Some(variance.sqrt())
    }
}
