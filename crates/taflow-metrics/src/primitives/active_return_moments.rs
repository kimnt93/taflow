use super::OnlineMoments;
use crate::PairedMetricInputState;

/// Moments of the returns of one side less those of the other, and the sizes
/// that say how much of their deviation is only rounding.
///
/// The returns themselves may move while their difference stands still, so the
/// error of each pair counts, and not one for the mean.
#[derive(Debug, Clone)]
pub(crate) struct ActiveReturnMoments {
    moments: OnlineMoments,
    /// Sum of the squares of both growth factors together.
    growth_squares: f64,
    /// Sum of the squares of both sizes of a return together.
    return_squares: f64,
    /// The largest of both growth factors together.
    largest_growth: f64,
    /// The largest of both sizes of a return together.
    largest_return: f64,
    /// The smallest and the largest difference.
    differences: [f64; 2],
}

impl Default for ActiveReturnMoments {
    fn default() -> Self {
        Self {
            moments: OnlineMoments::new(),
            growth_squares: 0.0,
            return_squares: 0.0,
            largest_growth: 0.0,
            largest_return: 0.0,
            differences: [f64::INFINITY, f64::NEG_INFINITY],
        }
    }
}

impl ActiveReturnMoments {
    pub(crate) fn append(&mut self, primary: f64, benchmark: f64) {
        let difference = primary - benchmark;
        self.moments.append(difference);
        let [least, most] = self.differences;
        self.differences = [least.min(difference), most.max(difference)];
        let growth = (1.0 + primary) + (1.0 + benchmark);
        let size = primary.abs() + benchmark.abs();
        self.growth_squares += growth * growth;
        self.return_squares += size * size;
        self.largest_growth = self.largest_growth.max(growth);
        self.largest_return = self.largest_return.max(size);
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn mean(&self) -> Option<f64> {
        self.moments.mean()
    }

    /// Sample deviation, and zero when it is only what the conversion of
    /// `input` to returns has rounded.
    ///
    /// Then no two differences are further apart than twice the error of the
    /// pair with the largest one. A real move on one of many still bars is.
    pub(crate) fn standard_deviation(&self, input: &PairedMetricInputState) -> Option<f64> {
        let variance = self.moments.variance(1)?;
        let error_of = |growth, size| {
            let primary = input.primary().rounding(growth, size);
            primary.max(input.benchmark().rounding(growth, size))
        };
        let count = self.moments.len() as f64;
        let usual = error_of(
            (self.growth_squares / count).sqrt(),
            (self.return_squares / count).sqrt(),
        );
        let largest = error_of(self.largest_growth, self.largest_return);
        let [least, most] = self.differences;
        // Returns as given have no error, and a sum that overflowed says nothing.
        if usual > 0.0
            && usual.is_finite()
            && variance < usual * usual
            && most - least <= 2.0 * largest
        {
            return Some(0.0);
        }
        Some(variance.sqrt())
    }
}
