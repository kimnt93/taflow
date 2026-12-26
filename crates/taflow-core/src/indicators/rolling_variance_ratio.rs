use super::input_contract::check_size;
use crate::error::{TaError, TaResult};
use crate::stream::invalid_period;
use std::collections::VecDeque;

/// The two variances that [`RollingVarianceRatio`] compares.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VarianceRatioOf {
    /// That of `a` and that of `b`; `q` has no effect.
    #[default]
    Series,
    /// That of the changes of the spread `a - b` over `q` bars, and `q` times that
    /// of its changes over one bar. In a long window it is near 1 for a random walk,
    /// below 1 for a spread that returns to its mean, above 1 for one that trends. For
    /// a random walk its mean is about `(period - 1 - q) / (period - 2)`.
    Horizons,
}

#[derive(Debug, Clone)]
pub struct RollingVarianceRatio {
    period: usize,
    q: usize,
    ratio_of: VarianceRatioOf,
    pairs: VecDeque<(f64, f64)>,
    value: Option<f64>,
}
impl RollingVarianceRatio {
    pub fn new(period: usize, q: usize) -> TaResult<Self> {
        if q == 0 {
            return Err(invalid_period("q", q, 1));
        }
        check_size("period", period)?;
        check_size("q", q)?;
        Ok(Self {
            period,
            q,
            ratio_of: VarianceRatioOf::default(),
            pairs: VecDeque::with_capacity(period),
            value: None,
        })
    }

    /// Selects the two variances, and starts anew.
    ///
    /// The horizons need a `q` of at least 2, and a period of at least `q + 2`.
    pub fn with_ratio_of(mut self, ratio_of: VarianceRatioOf) -> TaResult<Self> {
        if ratio_of == VarianceRatioOf::Horizons {
            if self.q < 2 {
                return Err(invalid_period("q", self.q, 2));
            }
            if self.period < self.q + 2 {
                return Err(TaError::InvalidParameter {
                    name: "period",
                    value: self.period.to_string(),
                    reason: "must be >= q + 2",
                });
            }
        }
        self.ratio_of = ratio_of;
        self.reset();
        Ok(self)
    }

    /// The variance ratio of Lo and MacKinlay with overlapping changes. Each variance
    /// is a mean over the number of its changes, without their correction for the mean
    /// that is taken from the same window. 1 for a spread whose changes are all equal.
    /// `None` when a value of the window is not finite.
    ///
    /// Changes that differ by no more than their rounding are equal. A pair is
    /// right to half an epsilon of `|a| + |b|`, its spread to one, a change to
    /// three with its own rounding, and the distance from the mean to four.
    fn ratio_of_horizons(&self) -> Option<f64> {
        let spread = |bar: usize| {
            let (a, b) = self.pairs[bar];
            a - b
        };
        let steps = self.period - 1;
        let mean = (spread(steps) - spread(0)) / steps as f64;
        // The mean square of the changes over some bars, around that mean.
        let variance = |bars: usize| {
            let excess = |bar: usize| spread(bar) - spread(bar - bars) - bars as f64 * mean;
            let squares: f64 = (bars..=steps).map(|bar| excess(bar).powi(2)).sum();
            squares / (steps + 1 - bars) as f64
        };
        let (short, long) = (variance(1), variance(self.q));
        if !(short + long).is_finite() {
            return None;
        }
        let sizes = self.pairs.iter().map(|(a, b)| a.abs() + b.abs());
        let rounding = 4.0 * f64::EPSILON * sizes.fold(0.0, f64::max);
        Some(if short.sqrt() <= rounding {
            1.0
        } else {
            long / (self.q as f64 * short)
        })
    }

    pub fn append(&mut self, a: f64, b: f64) -> Option<f64> {
        self.pairs.push_back((a, b));
        if self.pairs.len() > self.period {
            self.pairs.pop_front();
        }
        if self.ratio_of == VarianceRatioOf::Horizons {
            let is_full = self.pairs.len() == self.period;
            self.value = is_full.then(|| self.ratio_of_horizons()).flatten();
            return self.value;
        }
        self.value = (self.pairs.len() == self.period).then(|| {
            let mean = self.pairs.iter().map(|(x, _)| x).sum::<f64>() / self.period as f64;
            let var = self
                .pairs
                .iter()
                .map(|(x, _)| (x - mean).powi(2))
                .sum::<f64>();
            let mean_b = self.pairs.iter().map(|(_, y)| y).sum::<f64>() / self.period as f64;
            let var_b = self
                .pairs
                .iter()
                .map(|(_, y)| (y - mean_b).powi(2))
                .sum::<f64>();
            if var_b == 0.0 {
                0.0
            } else {
                var / var_b
            }
        });
        self.value
    }
    pub fn value(&self) -> Option<f64> {
        self.value
    }
    pub fn reset(&mut self) {
        self.pairs.clear();
        self.value = None;
    }
}
