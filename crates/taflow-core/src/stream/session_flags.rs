//! Session-boundary flags for aligned session identifiers.

/// Return a causal flag for the first bar of each session.
///
/// The first input is always a new session. Each later flag is true when the
/// current identifier differs from the previous identifier. The result has
/// Compute the session flags result for the supplied aligned series.
///
/// # Parameters
///
/// * `session_id` - Input series or configuration value.
///
/// # Returns
///
/// An aligned result with TA-Lib-compatible validation and warm-up values.
pub fn session_flags(session_id: &[f64]) -> Vec<bool> {
    session_changes(session_id)
}

/// Return true at the first bar and at each bar whose identifier is not equal to
/// the one before.
///
/// The identifiers are compared as they are, so that whole numbers of any size
/// keep all their digits. A NaN differs from every number and from another NaN.
pub fn session_changes<T: PartialEq>(session_id: &[T]) -> Vec<bool> {
    let mut flags = vec![false; session_id.len()];
    if let Some((first, rest)) = flags.split_first_mut() {
        *first = true;
        for (flag, pair) in rest.iter_mut().zip(session_id.windows(2)) {
            *flag = pair[1] != pair[0];
        }
    }
    flags
}
