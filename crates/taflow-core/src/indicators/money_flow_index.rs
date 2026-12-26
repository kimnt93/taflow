//! Incremental Money Flow Index (MFI).

use crate::error::TaResult;

use super::input_contract::{check_lengths, check_size};
use crate::stream::{invalid_period, Window};

/// Persistent Rust state or aligned output type for `MoneyFlowIndex`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct MoneyFlowIndex {
    period: usize,
    previous_typical_price: Option<f64>,
    /// The money flows of the window by the direction of their bar, with `0.0` in
    /// the other ring. The amount alone does not tell the direction: at a price
    /// below zero it is negative.
    rises: Window,
    falls: Window,
    positive_sum: f64,
    negative_sum: f64,
    value: Option<f64>,
    /// A flow below zero has come since the start or the last reset.
    below_zero: bool,
    /// Reusable scratch of rising and falling flows for
    /// [`Self::extend_slices_into`]. Held on the state so repeated bulk calls
    /// allocate at most once; never touched by [`Self::append`].
    flow_scratch: [Vec<f64>; 2],
}

impl MoneyFlowIndex {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new(period: usize) -> TaResult<Self> {
        if period < 2 {
            return Err(invalid_period("timeperiod", period, 2));
        }
        check_size("timeperiod", period)?;
        Ok(Self {
            period,
            previous_typical_price: None,
            rises: Window::new(period)?,
            falls: Window::new(period)?,
            positive_sum: 0.0,
            negative_sum: 0.0,
            value: None,
            below_zero: false,
            flow_scratch: [Vec::new(), Vec::new()],
        })
    }

    /// The money flow of the bar transition `previous -> typical` as the rising and
    /// the falling amount, of which one is `0.0`. A flow that is NaN counts as none.
    #[inline]
    fn split_flow(typical_price: f64, previous: f64, volume: f64) -> (f64, f64) {
        let money_flow = typical_price * volume;
        let amount = if money_flow.is_nan() { 0.0 } else { money_flow };
        let rises = typical_price > previous;
        let falls = typical_price < previous;
        (
            if rises { amount } else { 0.0 },
            if falls { amount } else { 0.0 },
        )
    }

    /// The index of the two sums; 0 when the flow of the window is below 1.
    ///
    /// Without a flow below zero, a negative sum below 0 is only a rounding error.
    #[inline]
    fn output(positive_sum: f64, negative_sum: f64, below_zero: bool) -> f64 {
        let total = positive_sum + negative_sum;
        if total < 1.0 {
            0.0
        } else if below_zero {
            100.0 * (positive_sum / total)
        } else if negative_sum > 0.0 {
            100.0 - 100.0 / (1.0 + positive_sum / negative_sum)
        } else {
            100.0
        }
    }

    /// Appends one HLCV bar and returns MFI after `timeperiod` price changes.
    pub fn append(&mut self, high: f64, low: f64, close: f64, volume: f64) -> Option<f64> {
        let typical_price = (high + low + close) / 3.0;
        let previous = self.previous_typical_price.replace(typical_price)?;

        let (rise, fall) = Self::split_flow(typical_price, previous, volume);
        self.below_zero |= rise < 0.0 || fall < 0.0;
        self.positive_sum = (self.positive_sum - self.rises.push(rise).unwrap_or(0.0)) + rise;
        self.negative_sum = (self.negative_sum - self.falls.push(fall).unwrap_or(0.0)) + fall;

        self.value = self
            .rises
            .is_full()
            .then(|| Self::output(self.positive_sum, self.negative_sum, self.below_zero));
        self.value
    }

    /// Bulk kernel: O(1) add/evict recurrence on the directional sums with
    /// both the new and the evicted flows derived directly from the input slices
    /// (the derivation is deterministic, so the evicted value is bit-identical to
    /// what the rings held). Outputs and post-run state are bit-identical to
    /// per-bar [`Self::append`].
    ///
    /// Two things keep the steady loop off the divider and off the branch
    /// predictor. The money flows are produced up front in one flat,
    /// autovectorizable pass, with the same expressions that `append` evaluates,
    /// and the loop then only slides two sums over the two arrays.
    pub fn extend_slices_into(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        volume: &[f64],
        output: &mut Vec<f64>,
    ) -> TaResult<()> {
        check_lengths(high.len(), [low.len(), close.len(), volume.len()])?;
        let period = self.period;
        let n = high.len();
        output.reserve(n);
        // Warm-up prologue. After `period + 1` appends the flow rings hold
        // exactly the flows of steps 1..=period of this slice (step 0 only
        // contributes when a previous typical price already existed, and the
        // ring keeps just the trailing `period` flows either way).
        let prologue = n.min(period + 1);
        for i in 0..prologue {
            output.push(
                self.append(high[i], low[i], close[i], volume[i])
                    .unwrap_or(f64::NAN),
            );
        }
        if n <= period + 1 {
            return Ok(());
        }
        // Flat prepass: the flows of the transition `i-1 -> i` stand at `i`, as
        // `Self::split_flow` returns them. Element 0 has no predecessor and is
        // never read.
        let [mut rises, mut falls] = std::mem::take(&mut self.flow_scratch);
        rises.resize(n, 0.0);
        falls.resize(n, 0.0);
        for i in 1..n {
            let typical_price = (high[i] + low[i] + close[i]) / 3.0;
            let previous = (high[i - 1] + low[i - 1] + close[i - 1]) / 3.0;
            (rises[i], falls[i]) = Self::split_flow(typical_price, previous, volume[i]);
        }

        let mut positive_sum = self.positive_sum;
        let mut negative_sum = self.negative_sum;
        let mut below_zero = self.below_zero;
        let mut last = f64::NAN;
        // Write through a pre-sized slice: `push`'s length write-back would sit
        // on the critical path of every iteration.
        let base = output.len();
        output.resize(base + n - period - 1, f64::NAN);
        let results = &mut output[base..];
        for (slot, i) in results.iter_mut().zip((period + 1)..n) {
            // Evicted elements: the flows generated `period` steps ago.
            positive_sum = (positive_sum - rises[i - period]) + rises[i];
            negative_sum = (negative_sum - falls[i - period]) + falls[i];
            below_zero |= (rises[i] < 0.0) | (falls[i] < 0.0);
            last = Self::output(positive_sum, negative_sum, below_zero);
            *slot = last;
        }
        self.positive_sum = positive_sum;
        self.negative_sum = negative_sum;
        self.below_zero = below_zero;
        self.previous_typical_price = Some((high[n - 1] + low[n - 1] + close[n - 1]) / 3.0);
        self.value = Some(last);
        // Rebuild the flow rings so subsequent appends continue bit-identically.
        self.rises.clear();
        self.falls.clear();
        for i in n - period..n {
            self.rises.push(rises[i]);
            self.falls.push(falls[i]);
        }
        self.flow_scratch = [rises, falls];
        Ok(())
    }

    /// Computes or updates `extend_slice` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn extend_slice(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        volume: &[f64],
    ) -> TaResult<Vec<Option<f64>>> {
        check_lengths(high.len(), [low.len(), close.len(), volume.len()])?;
        Ok(high
            .iter()
            .zip(low)
            .zip(close)
            .zip(volume)
            .map(|(((&high, &low), &close), &volume)| self.append(high, low, close, volume))
            .collect())
    }

    /// Computes or updates `value` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn value(&self) -> Option<f64> {
        self.value
    }

    /// Computes or updates `reset` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn reset(&mut self) {
        self.previous_typical_price = None;
        self.rises.clear();
        self.falls.clear();
        self.positive_sum = 0.0;
        self.negative_sum = 0.0;
        self.below_zero = false;
        self.value = None;
    }
}
