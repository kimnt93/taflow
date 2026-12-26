//! What the ratios of an equity to its drawdown are measured in.

/// The unit of the numerator of `RollingCalmar` and `RollingRecoveryFactor`.
///
/// The drawdown below it is a fraction of the peak with both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EquityBasis {
    /// The unit of the equity: twice the equity gives twice the ratio.
    #[default]
    Absolute,
    /// A fraction of the equity, so that its scale does not matter.
    Fraction,
}

/// The largest drawdown as a fraction of the peak before it, 0 without one.
///
/// `None` when an equity is not finite, or the first one is not above 0: then a
/// fraction of it has no meaning.
pub(crate) fn largest_drawdown<'a>(equity: impl IntoIterator<Item = &'a f64>) -> Option<f64> {
    let (mut peak, mut largest) = (0.0, 0.0);
    for &value in equity {
        if !value.is_finite() || (peak == 0.0 && value <= 0.0) {
            return None;
        }
        if value > peak {
            peak = value;
        } else {
            largest = f64::max(largest, (peak - value) / peak);
        }
    }
    Some(largest)
}
