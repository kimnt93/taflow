//! Checks that a state makes before it allocates, loops or changes anything.

use crate::error::{TaError, TaResult};

/// Largest value of a parameter that sizes a buffer or a loop, or counts bars.
pub(crate) const LARGEST_SIZE: usize = 1 << 24;

/// Largest number of values in several windows, or in a square matrix.
pub(crate) const LARGEST_TOTAL: usize = 1 << 27;

/// The infinities that a float parameter takes.
///
/// An infinity is refused when, on moving prices, it gives a NaN that 1e300 does
/// not give, or only NaN. An infinite output is a result, and a NaN from a window
/// without movement (infinity times 0) is no reason to refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Infinities {
    Refused,
    Positive,
    Both,
}

/// Refuses bulk inputs that are not all `expected` long.
pub(crate) fn check_lengths<const N: usize>(expected: usize, others: [usize; N]) -> TaResult<()> {
    match others.into_iter().find(|&got| got != expected) {
        Some(got) => Err(TaError::LengthMismatch { expected, got }),
        None => Ok(()),
    }
}

/// Refuses a size parameter above [`LARGEST_SIZE`].
pub(crate) fn check_size(name: &'static str, size: usize) -> TaResult<()> {
    let reason = "must be <= 16777216";
    check_computed_size(name, size, reason, Some(size), LARGEST_SIZE).map(|_| ())
}

/// Returns a size computed from parameters, or refuses it above `largest`.
///
/// `size` is `None` when its calculation overflowed.
pub(crate) fn check_computed_size(
    name: &'static str,
    value: impl ToString,
    reason: &'static str,
    size: Option<usize>,
    largest: usize,
) -> TaResult<usize> {
    match size {
        Some(size) if size <= largest => Ok(size),
        _ => Err(TaError::InvalidParameter {
            name,
            value: value.to_string(),
            reason,
        }),
    }
}

/// Refuses NaN, and each infinity that is not in `infinities`.
pub(crate) fn check_float(name: &'static str, value: f64, infinities: Infinities) -> TaResult<()> {
    let (accepted, reason) = match infinities {
        Infinities::Refused => (value.is_finite(), "must be finite"),
        Infinities::Positive => (
            value.is_finite() || value == f64::INFINITY,
            "must be finite or positive infinity",
        ),
        Infinities::Both => (!value.is_nan(), "must not be NaN"),
    };
    if accepted {
        return Ok(());
    }
    Err(TaError::InvalidParameter {
        name,
        value: value.to_string(),
        reason,
    })
}
