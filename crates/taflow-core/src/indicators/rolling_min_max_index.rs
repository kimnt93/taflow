use super::input_contract::check_size;
use crate::error::TaResult;
use crate::stream::rolling_extrema::{tracked_index_rescan_into, MonotonicArgmax, MonotonicArgmin};

/// Bars of the lowest and the highest value of the window.
///
/// Both are 0 during warm-up, and `usize::MAX`, which means "no index", while
/// the window holds a NaN. The histories hold NaN there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollingMinMaxIndexValue {
    pub minimum: usize,
    pub maximum: usize,
}

#[derive(Debug, Clone)]
pub struct RollingMinMaxIndex {
    maximum: MonotonicArgmax,
    minimum: MonotonicArgmin,
    value: Option<RollingMinMaxIndexValue>,
}

/// An index as the public value holds it, which has no NaN.
fn whole(index: f64) -> usize {
    if index.is_nan() {
        usize::MAX
    } else {
        index as usize
    }
}

impl RollingMinMaxIndex {
    pub fn new(period: usize) -> TaResult<Self> {
        check_size("timeperiod", period)?;
        Ok(Self {
            maximum: MonotonicArgmax::new(period)?,
            minimum: MonotonicArgmin::new(period)?,
            value: None,
        })
    }

    pub fn append(&mut self, input: f64) -> RollingMinMaxIndexValue {
        let (minimum, maximum) = self.step(input);
        self.store(minimum, maximum)
    }

    fn step(&mut self, input: f64) -> (f64, f64) {
        (
            self.minimum.append(input).unwrap_or(0.0),
            self.maximum.append(input).unwrap_or(0.0),
        )
    }

    fn store(&mut self, minimum: f64, maximum: f64) -> RollingMinMaxIndexValue {
        let value = RollingMinMaxIndexValue {
            minimum: whole(minimum),
            maximum: whole(maximum),
        };
        self.value = Some(value);
        value
    }

    pub fn extend_slices_into(
        &mut self,
        inputs: &[f64],
        min_out: &mut Vec<f64>,
        max_out: &mut Vec<f64>,
    ) {
        let period = self.maximum.period();
        if self.maximum.count() == 0 && inputs.len() >= period {
            let min_start = min_out.len();
            let max_start = max_out.len();
            min_out.resize(min_start + inputs.len(), 0.0);
            max_out.resize(max_start + inputs.len(), 0.0);
            let minimum =
                tracked_index_rescan_into::<false>(inputs, period, &mut min_out[min_start..]);
            let maximum =
                tracked_index_rescan_into::<true>(inputs, period, &mut max_out[max_start..]);
            self.minimum.rebuild_from_full_run(inputs, minimum);
            self.maximum.rebuild_from_full_run(inputs, maximum);
            self.store(
                *min_out.last().expect("at least one warmed bar"),
                *max_out.last().expect("at least one warmed bar"),
            );
            return;
        }
        min_out.reserve(inputs.len());
        max_out.reserve(inputs.len());
        let mut last = None;
        for &input in inputs {
            let (minimum, maximum) = self.step(input);
            min_out.push(minimum);
            max_out.push(maximum);
            last = Some((minimum, maximum));
        }
        if let Some((minimum, maximum)) = last {
            self.store(minimum, maximum);
        }
    }

    pub fn value(&self) -> Option<RollingMinMaxIndexValue> {
        self.value
    }

    pub fn reset(&mut self) {
        self.maximum.reset();
        self.minimum.reset();
        self.value = None;
    }
}
