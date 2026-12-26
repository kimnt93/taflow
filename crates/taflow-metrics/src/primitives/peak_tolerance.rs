use super::DrawdownState;

/// How far below its peak an equity counts as back at the peak.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PeakTolerance {
    /// Not at all: one unit in the last place below the peak is a drawdown.
    #[default]
    Zero,
    /// As far as rounding alone can take it since the peak: about 7e-16 of the equity
    /// for each return that is not 0, and more after a fall of nearly everything. A
    /// real loss below that is no drawdown either.
    Rounding,
}

/// Tells an equity that is back at its peak from one in a drawdown.
#[derive(Debug, Clone)]
pub(crate) struct PeakReturn {
    tolerance: PeakTolerance,
    peak: f64,
    rounding: f64,
}

impl PeakReturn {
    pub(crate) fn new(tolerance: PeakTolerance) -> Self {
        Self {
            tolerance,
            peak: 1.0,
            rounding: f64::EPSILON,
        }
    }

    /// The drawdown after a return that `state` has taken, 0 when rounding alone
    /// can be what separates the wealth from its peak.
    ///
    /// The bound is relative to the wealth. It starts with one epsilon: two levels
    /// that are each right to half of their last place. A return and the growth
    /// `1 + return` add their rounding with each bar, except a return of 0, which
    /// leaves the wealth as it is:
    ///
    /// - the quotient of two levels, the sum and the product: half an epsilon each;
    /// - with log returns, in place of the quotient, the last place of the
    ///   logarithm: at most two epsilon while a bar grows less than 7 times;
    /// - the last place of the return itself, at most one epsilon of it, which is
    ///   much of the growth when nearly all is lost.
    #[inline]
    pub(crate) fn drawdown(&mut self, simple_return: f64, state: &DrawdownState) -> f64 {
        let drawdown = state
            .current_drawdown()
            .expect("an appended return always produces a drawdown");
        if self.tolerance == PeakTolerance::Zero {
            return drawdown;
        }
        if state.peak() != self.peak {
            self.peak = state.peak();
            self.rounding = f64::EPSILON;
            return drawdown;
        }
        if self.is_beyond_rounding(simple_return, state.wealth()) {
            drawdown
        } else {
            0.0
        }
    }

    /// Whether the wealth after a return is below its peak by more than rounding can
    /// explain, whatever the tolerance: for a metric that needs no depth, which costs
    /// a division for each bar. Nothing is below a peak above the largest float.
    #[inline(always)]
    pub(crate) fn is_below(&mut self, simple_return: f64, wealth: f64) -> bool {
        if wealth > self.peak {
            self.peak = wealth;
            self.rounding = f64::EPSILON;
            return false;
        }
        self.is_beyond_rounding(simple_return, wealth) && self.peak < f64::INFINITY
    }

    /// Adds the rounding of a return that brought no new peak, and compares.
    #[inline(always)]
    fn is_beyond_rounding(&mut self, simple_return: f64, wealth: f64) -> bool {
        if simple_return != 0.0 {
            let lost = simple_return.abs() / (1.0 + simple_return);
            self.rounding += f64::EPSILON * (3.0 + lost);
        }
        // After a total loss this is NaN, which is not a return to the peak.
        let is_back = self.peak - wealth <= self.rounding * wealth;
        !is_back
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new(self.tolerance);
    }
}
