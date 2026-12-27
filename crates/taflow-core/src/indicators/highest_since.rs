//! Persistent highest-since-condition state.

use super::extreme_before_first::ExtremeBeforeFirst;

/// Track the maximum input since the latest true condition, inclusively.
#[derive(Debug, Clone, Default)]
pub struct HighestSince {
    before_first: ExtremeBeforeFirst,
    extreme: Option<f64>,
    value: Option<f64>,
}

impl HighestSince {
    pub fn new() -> Self {
        Self::default()
    }

    /// Selects what comes before the first true condition, and starts anew.
    #[must_use]
    pub fn with_before_first(mut self, before_first: ExtremeBeforeFirst) -> Self {
        self.before_first = before_first;
        self.reset();
        self
    }

    pub fn append(&mut self, condition: bool, input: f64) -> Option<f64> {
        self.extreme = match self.extreme {
            _ if condition => Some(input),
            Some(value) => Some(value.max(input)),
            None if self.before_first == ExtremeBeforeFirst::Start => Some(input),
            None => None,
        };
        self.value = self.extreme;
        self.value
    }

    pub fn value(&self) -> Option<f64> {
        self.value
    }

    pub fn reset(&mut self) {
        self.extreme = None;
        self.value = None;
    }
}
