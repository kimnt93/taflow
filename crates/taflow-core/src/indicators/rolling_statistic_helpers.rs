use std::collections::VecDeque;

use crate::error::TaResult;
use crate::stream::operator_states::validate_period;

#[derive(Debug, Clone)]
pub(crate) struct RollingValues {
    values: VecDeque<f64>,
    period: usize,
}

impl RollingValues {
    pub(crate) fn new(period: usize) -> TaResult<Self> {
        validate_period(period)?;
        Ok(Self {
            values: VecDeque::with_capacity(period),
            period,
        })
    }

    pub(crate) fn push(&mut self, value: f64) {
        if self.values.len() == self.period {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }

    pub(crate) fn is_full(&self) -> bool {
        self.values.len() == self.period
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &f64> {
        self.values.iter()
    }

    pub(crate) fn window(&self) -> &VecDeque<f64> {
        &self.values
    }

    pub(crate) fn clear(&mut self) {
        self.values.clear();
    }
}
