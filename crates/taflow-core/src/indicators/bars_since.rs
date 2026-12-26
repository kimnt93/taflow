//! Persistent bars-since counter.

/// What [`BarsSince`] gives before the first true condition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BeforeFirst {
    /// A count from 0, as if the bar before the first one were true.
    #[default]
    Zero,
    /// No value: there is no true condition to count from.
    Nan,
}

/// Count bars since the most recent true condition, resetting to zero on true.
#[derive(Debug, Clone, Default)]
pub struct BarsSince {
    before_first: BeforeFirst,
    count: Option<usize>,
    value: Option<f64>,
}

impl BarsSince {
    pub fn new() -> Self {
        Self::default()
    }

    /// Selects what comes before the first true condition, and starts anew.
    #[must_use]
    pub fn with_before_first(mut self, before_first: BeforeFirst) -> Self {
        self.before_first = before_first;
        self.reset();
        self
    }

    pub fn append(&mut self, condition: bool) -> Option<f64> {
        self.count = match self.count {
            _ if condition => Some(0),
            Some(count) => Some(count + 1),
            None if self.before_first == BeforeFirst::Zero => Some(0),
            None => None,
        };
        self.value = self.count.map(|value| value as f64);
        self.value
    }

    /// Appends a slice, and adds a count for each condition to `output`: NaN where
    /// [`Self::append`] gives `None`.
    pub fn extend_slice_into(&mut self, conditions: &[bool], output: &mut Vec<f64>) {
        // Only the bars before the first count can be without one.
        let mut rest = conditions.iter();
        while self.count.is_none() {
            let Some(&condition) = rest.next() else {
                return;
            };
            output.push(self.append(condition).unwrap_or(f64::NAN));
        }
        let mut count = self.count.unwrap_or(0);
        output.extend(rest.map(|&condition| {
            count = if condition { 0 } else { count + 1 };
            count as f64
        }));
        self.count = Some(count);
        self.value = Some(count as f64);
    }

    pub fn value(&self) -> Option<f64> {
        self.value
    }

    pub fn reset(&mut self) {
        self.count = None;
        self.value = None;
    }
}
