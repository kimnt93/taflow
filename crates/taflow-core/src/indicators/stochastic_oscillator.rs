//! Stateful Stochastic Oscillator.
//!
//! STOCH maintains rolling high/low extrema for fast %K, then feeds each
//! warmed value through independently selectable slow-%K and slow-%D moving
//! averages.

use crate::error::TaResult;
use crate::indicators::{RollingMaximum, RollingMinimum};
use crate::ma_type::MaType;

use super::input_contract::{check_lengths, check_size};
use crate::stream::{
    moving_average_dispatcher::MovingAverageDispatcher, rolling_extrema::holds_nan,
    StreamingIndicator,
};

/// One aligned slow %K and slow %D observation.
#[derive(Debug, Clone, Copy, PartialEq)]
/// Persistent Rust state or aligned output type for `StochasticOscillatorValue`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct StochasticOscillatorValue {
    pub slowk: f64,
    pub slowd: f64,
}

/// The output while the extrema or the averages have no value after a NaN.
const MISSING: StochasticOscillatorValue = StochasticOscillatorValue {
    slowk: f64::NAN,
    slowd: f64::NAN,
};

/// Incremental STOCH with amortized constant work per bar.
///
/// Both outputs are NaN while the window holds a NaN in high or in low. The
/// moving averages start again after it, so no output mixes bars from before
/// and after the gap.
/// Persistent Rust state or aligned output type for `StochasticOscillator`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct StochasticOscillator {
    highest: RollingMaximum,
    lowest: RollingMinimum,
    slowk: MovingAverageDispatcher,
    slowd: MovingAverageDispatcher,
    lookback: usize,
    /// The last full window held a NaN.
    gap: bool,
    value: Option<StochasticOscillatorValue>,
}

impl StochasticOscillator {
    /// Creates a STOCH state for the selected smoothing types.
    pub fn new(
        fastk_period: usize,
        slowk_period: usize,
        slowk_matype: MaType,
        slowd_period: usize,
        slowd_matype: MaType,
    ) -> TaResult<Self> {
        check_size("fast_k_period", fastk_period)?;
        check_size("slow_k_period", slowk_period)?;
        check_size("slow_d_period", slowd_period)?;
        Ok(Self {
            highest: RollingMaximum::new(fastk_period)?,
            lowest: RollingMinimum::new(fastk_period)?,
            slowk: MovingAverageDispatcher::new(slowk_period, slowk_matype)?,
            slowd: MovingAverageDispatcher::new(slowd_period, slowd_matype)?,
            lookback: (fastk_period - 1)
                .saturating_add(slowk_matype.lookback(slowk_period))
                .saturating_add(slowd_matype.lookback(slowd_period)),
            gap: false,
            value: None,
        })
    }

    #[inline]
    fn fast_k(highest: f64, lowest: f64, close: f64) -> f64 {
        let divisor = (highest - lowest) / 100.0;
        if divisor.abs() >= 1.0e-14 {
            (close - lowest) / divisor
        } else {
            0.0
        }
    }

    /// Starts the averages again with the first window after a NaN.
    #[inline]
    fn restart_after_gap(&mut self) {
        if self.gap {
            self.gap = false;
            self.slowk.reset();
            self.slowd.reset();
        }
    }

    /// Appends one high, low, and close bar.
    pub fn append(&mut self, high: f64, low: f64, close: f64) -> Option<StochasticOscillatorValue> {
        let (highest, lowest) = self.highest.append(high).zip(self.lowest.append(low))?;
        let value = if highest.is_nan() || lowest.is_nan() {
            self.gap = true;
            None
        } else {
            self.restart_after_gap();
            self.slowk
                .append(Self::fast_k(highest, lowest, close))
                .and_then(|slowk| {
                    self.slowd
                        .append(slowk)
                        .map(|slowd| StochasticOscillatorValue { slowk, slowd })
                })
        };
        self.value = (self.highest.count() > self.lookback).then(|| value.unwrap_or(MISSING));
        self.value
    }

    /// Bulk kernel: vHGW sliding extrema for the fast %K window (via the
    /// `RollingMaximum`/`RollingMinimum` bulk paths, which also rebuild their deques),
    /// then the slow %K and slow %D moving averages are each driven by ONE
    /// bulk call instead of a per-bar dispatch.
    ///
    /// The MA seeds are order dependent, so each stage is fed its own inputs in
    /// the exact order [`Self::append`] would: the warm-up bars go through
    /// `append` one at a time (that is where `Option` warm-up and a genuine
    /// `NaN` output are indistinguishable), and the warmed remainder goes
    /// through the state's own bulk kernel, which is itself bit-identical to
    /// per-bar `append`. Outputs and post-run state are bit-identical to
    /// per-bar [`Self::append`]; warm-up bars are NaN.
    pub fn extend_slices_into(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        slowk_out: &mut Vec<f64>,
        slowd_out: &mut Vec<f64>,
    ) -> TaResult<()> {
        check_lengths(high.len(), [low.len(), close.len()])?;
        let n = high.len();
        slowk_out.reserve(n);
        slowd_out.reserve(n);
        let period = self.highest.period();
        let consumed = self.highest.count();
        let mut highest = Vec::with_capacity(n);
        let mut lowest = Vec::with_capacity(n);
        self.highest.extend_slice_into(high, &mut highest);
        self.lowest.extend_slice_into(low, &mut lowest);

        // Bars before the fast %K window fills emit NaN and feed nothing.
        let unwarmed = (period - 1).saturating_sub(consumed).min(n);
        slowk_out.resize(slowk_out.len() + unwarmed, f64::NAN);
        slowd_out.resize(slowd_out.len() + unwarmed, f64::NAN);

        let gaps = holds_nan(&highest[unwarmed..]) || holds_nan(&lowest[unwarmed..]);
        let is_gap =
            |highest: &[f64], index: usize| highest[index].is_nan() || lowest[index].is_nan();
        let mut start = unwarmed;
        while start < n {
            if gaps && is_gap(&highest, start) {
                self.gap = true;
                slowk_out.push(f64::NAN);
                slowd_out.push(f64::NAN);
                start += 1;
                continue;
            }
            let end = if gaps {
                (start..n)
                    .find(|&index| is_gap(&highest, index))
                    .unwrap_or(n)
            } else {
                n
            };
            // Fast %K in place over the extrema buffer.
            let bars = lowest[start..end].iter().zip(&close[start..end]);
            for (slot, (&lowest, &close)) in highest[start..end].iter_mut().zip(bars) {
                *slot = Self::fast_k(*slot, lowest, close);
            }
            self.average_into(&highest[start..end], slowk_out, slowd_out);
            start = end;
        }
        if n != 0 {
            self.value = (consumed + n > self.lookback).then(|| StochasticOscillatorValue {
                slowk: slowk_out[slowk_out.len() - 1],
                slowd: slowd_out[slowd_out.len() - 1],
            });
        }
        Ok(())
    }

    /// Slow %K straight into its output cache, then slow %D over the warmed
    /// slow %K values only — exactly the `and_then` chain [`Self::append`]
    /// walks. Neither stage needs a temporary buffer.
    fn average_into(&mut self, fastk: &[f64], slowk_out: &mut Vec<f64>, slowd_out: &mut Vec<f64>) {
        self.restart_after_gap();
        let start = slowk_out.len();
        let slowk_unwarmed = Self::drive_until_warm(&mut self.slowk, fastk, slowk_out);
        let warmed_slowk = start + slowk_unwarmed;
        slowd_out.resize(slowd_out.len() + slowk_unwarmed, f64::NAN);
        let slowd_unwarmed =
            Self::drive_until_warm(&mut self.slowd, &slowk_out[warmed_slowk..], slowd_out);
        // A bar is emitted only once BOTH stages are warm, matching the
        // `and_then` chain: slow %K is NaN too while slow %D still warms.
        slowk_out[warmed_slowk..warmed_slowk + slowd_unwarmed].fill(f64::NAN);
    }

    /// Feeds `inputs` through `state`, appending one `f64` per bar, and returns
    /// the number of leading warm-up bars.
    ///
    /// Warm-up bars go one at a time so a warmed `NaN` output can never be
    /// mistaken for warm-up; the warmed tail runs through the state's bulk
    /// kernel in a single dispatch.
    fn drive_until_warm(
        state: &mut MovingAverageDispatcher,
        inputs: &[f64],
        output: &mut Vec<f64>,
    ) -> usize {
        if state.is_warm() {
            state.extend_slice_into(inputs, output);
            return 0;
        }
        let mut unwarmed = 0usize;
        let mut consumed = 0usize;
        while consumed < inputs.len() {
            let value = state.append(inputs[consumed]);
            consumed += 1;
            match value {
                Some(value) => {
                    output.push(value);
                    break;
                }
                None => {
                    output.push(f64::NAN);
                    unwarmed += 1;
                }
            }
        }
        state.extend_slice_into(&inputs[consumed..], output);
        unwarmed
    }

    /// Returns the latest warmed output.
    pub fn value(&self) -> Option<StochasticOscillatorValue> {
        self.value
    }

    /// Restores the post-construction state while retaining allocated buffers.
    pub fn reset(&mut self) {
        self.highest.reset();
        self.lowest.reset();
        self.slowk.reset();
        self.slowd.reset();
        self.gap = false;
        self.value = None;
    }
}
