use super::OnlineMoments;
use crate::PairedMetricInputState;

/// Moments of the returns of one side less those of the other, and the sizes
/// that say how much of their deviation is only rounding.
///
/// The returns themselves may move while their difference stands still, so the
/// error of each pair counts, and not one for the mean.
#[derive(Debug, Clone, Default)]
pub(crate) struct ActiveReturnMoments {
    moments: OnlineMoments,
    /// Sum of the squares of both growth factors together.
    growth_squares: f64,
    /// Sum of the squares of both sizes of a return together.
    return_squares: f64,
}

impl ActiveReturnMoments {
    pub(crate) fn append(&mut self, primary: f64, benchmark: f64) {
        self.moments.append(primary - benchmark);
        let growth = (1.0 + primary) + (1.0 + benchmark);
        let size = primary.abs() + benchmark.abs();
        self.growth_squares += growth * growth;
        self.return_squares += size * size;
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn mean(&self) -> Option<f64> {
        self.moments.mean()
    }

    /// Sample deviation, and zero when it is only what the conversion of
    /// `input` to returns has rounded.
    pub(crate) fn standard_deviation(&self, input: &PairedMetricInputState) -> Option<f64> {
        let variance = self.moments.variance(1)?;
        let count = self.moments.len() as f64;
        let growth = (self.growth_squares / count).sqrt();
        let size = (self.return_squares / count).sqrt();
        let rounding = input
            .primary()
            .rounding(growth, size)
            .max(input.benchmark().rounding(growth, size));
        if variance < rounding * rounding {
            return Some(0.0);
        }
        Some(variance.sqrt())
    }
}
