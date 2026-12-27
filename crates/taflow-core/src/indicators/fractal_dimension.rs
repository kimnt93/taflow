use super::input_contract::check_size;
use crate::error::TaResult;
use crate::indicators::hurst::Hurst;

/// The series of which [`FractalDimension`] takes the rescaled range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RescaledRangeOf {
    /// The prices themselves. Their dimension is far too low, and often exactly 1.
    #[default]
    Prices,
    /// The log returns, as the method asks for.
    Returns,
}

/// Causal rolling fractal dimension defined as `2 - Hurst`.
#[derive(Debug, Clone)]
pub struct FractalDimension {
    rescaled_range_of: RescaledRangeOf,
    period: usize,
    previous: Option<f64>,
    /// Bars until the window holds only returns of two prices above 0.
    bars_without: usize,
    hurst: Hurst,
    value: Option<f64>,
}

impl FractalDimension {
    pub fn new(period: usize) -> TaResult<Self> {
        check_size("timeperiod", period)?;
        Ok(Self {
            rescaled_range_of: RescaledRangeOf::default(),
            period,
            previous: None,
            bars_without: 0,
            hurst: Hurst::new(period, 2)?,
            value: None,
        })
    }

    /// Selects the series, and starts anew. With the returns the first value comes one
    /// bar later.
    #[must_use]
    pub fn with_rescaled_range_of(mut self, rescaled_range_of: RescaledRangeOf) -> Self {
        self.rescaled_range_of = rescaled_range_of;
        let is_of_returns = rescaled_range_of == RescaledRangeOf::Returns;
        self.hurst = self.hurst.with_equal_skipped(is_of_returns);
        self.reset();
        self
    }

    /// The exponent of the returns up to a price. `None` while a price of the window is
    /// not a finite number above 0.
    fn append_return(&mut self, price: f64) -> Option<f64> {
        let previous = self.previous.replace(price)?;
        let is_price = |price: f64| price.is_finite() && price > 0.0;
        let change = if is_price(previous) && is_price(price) {
            self.bars_without = self.bars_without.saturating_sub(1);
            (price / previous).ln()
        } else {
            self.bars_without = self.period;
            0.0
        };
        let hurst = self.hurst.append(change);
        hurst.filter(|_| self.bars_without == 0)
    }

    pub fn append(&mut self, input: f64) -> Option<f64> {
        let hurst = match self.rescaled_range_of {
            RescaledRangeOf::Prices => self.hurst.append(input),
            RescaledRangeOf::Returns => self.append_return(input),
        };
        self.value = hurst.map(|hurst| 2.0 - hurst);
        self.value
    }

    pub fn value(&self) -> Option<f64> {
        self.value
    }

    pub fn reset(&mut self) {
        self.hurst.reset();
        self.previous = None;
        self.bars_without = 0;
        self.value = None;
    }
}
