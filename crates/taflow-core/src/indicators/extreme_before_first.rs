//! What an extreme since a condition is before the condition was true.

/// What [`HighestSince`](super::HighestSince) and [`LowestSince`](super::LowestSince)
/// give before the first true condition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ExtremeBeforeFirst {
    /// The extreme since the first bar, as if its condition were true.
    #[default]
    Start,
    /// No value: there is no true condition to start from.
    Nan,
}
