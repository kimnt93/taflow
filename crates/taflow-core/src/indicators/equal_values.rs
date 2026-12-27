//! Windows in which a value stands still.

/// Tells whether the values are all equal.
///
/// The mean of such a window can be off by its last digit. Its variance is then above 0
/// without a reason, and a ratio to it is one rounding error over another. On a moving
/// price the search ends at the second value.
#[inline]
pub(crate) fn all_equal(mut values: impl Iterator<Item = f64>) -> bool {
    let first = values.next();
    values.all(|value| Some(value) == first)
}
