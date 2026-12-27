use super::input_contract::check_size;
use crate::error::TaResult;
use crate::indicators::rolling_statistic_helpers::RollingValues;
use crate::stream::StreamingIndicator;

/// The line that [`ProjectionBands`] gives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProjectionCenter {
    /// The mean of the window. It projects nothing.
    #[default]
    Mean,
    /// The middle between the two projection bands of the series.
    Bands,
}

/// The centre of a window of one series.
///
/// The bands of Widner need the highs and the lows. Here both are those of one series:
/// every value of the window is moved along the least-squares line of the window to the
/// last bar, and the bands are the largest and the smallest of these.
#[derive(Debug, Clone)]
pub struct ProjectionBands {
    center: ProjectionCenter,
    period: usize,
    values: RollingValues,
    value: Option<f64>,
}
impl ProjectionBands {
    pub fn new(period: usize) -> TaResult<Self> {
        check_size("period", period)?;
        Ok(Self {
            center: ProjectionCenter::default(),
            period,
            values: RollingValues::new(period)?,
            value: None,
        })
    }

    /// Selects the line, and starts anew.
    #[must_use]
    pub fn with_center(mut self, center: ProjectionCenter) -> Self {
        self.center = center;
        self.reset();
        self
    }

    /// The middle of the bands of a full window. `None` while it holds a value that is
    /// not finite.
    fn middle_of_bands(&self) -> Option<f64> {
        let window = self.values.window();
        let last = *window.back()?;
        // The sum over the bars of (2 bar - (n - 1)) y is 2 Sxy, and that of the squares
        // of the same weights is n (n^2 - 1) / 3. A still window adds only zeros.
        let count = self.period as f64;
        let twice_products = window
            .iter()
            .enumerate()
            .map(|(bar, value)| (2.0 * bar as f64 - (count - 1.0)) * (value - last))
            .sum::<f64>();
        let slope = if self.period > 1 {
            6.0 * twice_products / (count * (count * count - 1.0))
        } else {
            0.0
        };
        if !slope.is_finite() || !last.is_finite() {
            return None;
        }
        let (mut highest, mut lowest) = (f64::NEG_INFINITY, f64::INFINITY);
        for (back, value) in window.iter().rev().enumerate() {
            let moved = value + slope * back as f64;
            highest = highest.max(moved);
            lowest = lowest.min(moved);
        }
        Some((highest + lowest) / 2.0)
    }

    pub fn append(&mut self, x: f64) -> Option<f64> {
        self.values.push(x);
        self.value = match self.center {
            _ if !self.values.is_full() => None,
            ProjectionCenter::Mean => {
                Some(self.values.window().iter().sum::<f64>() / self.period as f64)
            }
            ProjectionCenter::Bands => self.middle_of_bands(),
        };
        self.value
    }
    pub fn value(&self) -> Option<f64> {
        self.value
    }
    pub fn reset(&mut self) {
        self.values.clear();
        self.value = None;
    }
}
impl StreamingIndicator for ProjectionBands {
    type Output = f64;
    fn append(&mut self, x: f64) -> Option<f64> {
        Self::append(self, x)
    }
    fn value(&self) -> Option<f64> {
        self.value
    }
    fn reset(&mut self) {
        Self::reset(self)
    }
}
