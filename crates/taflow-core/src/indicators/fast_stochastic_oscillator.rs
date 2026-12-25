//! Stateful Fast Stochastic Oscillator.
//!
//! STOCHF maintains rolling high/low extrema for fast %K and feeds that value
//! into the selected incremental moving average for fast %D.

use crate::error::{TaError, TaResult};
use crate::indicators::{RollingMaximum, RollingMinimum};
use crate::ma_type::MaType;

use crate::stream::{moving_average_dispatcher::MovingAverageDispatcher, StreamingIndicator};

/// One aligned fast %K and fast %D observation.
#[derive(Debug, Clone, Copy, PartialEq)]
/// Persistent Rust state or aligned output type for `FastStochasticOscillatorValue`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct FastStochasticOscillatorValue {
    pub fastk: f64,
    pub fastd: f64,
}

/// The output while the extrema or the averages have no value after a NaN.
const MISSING: FastStochasticOscillatorValue = FastStochasticOscillatorValue {
    fastk: f64::NAN,
    fastd: f64::NAN,
};

/// Incremental STOCHF with amortized constant work per bar.
///
/// Both outputs are NaN while the window holds a NaN in high or in low. The
/// moving average starts again after it, so no output mixes bars from before
/// and after the gap.
/// Persistent Rust state or aligned output type for `FastStochasticOscillator`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct FastStochasticOscillator {
    highest: RollingMaximum,
    lowest: RollingMinimum,
    fastd: MovingAverageDispatcher,
    lookback: usize,
    /// The last full window held a NaN.
    gap: bool,
    value: Option<FastStochasticOscillatorValue>,
}

impl FastStochasticOscillator {
    /// Creates a STOCHF state for the selected fast %D moving-average type.
    pub fn new(fastk_period: usize, fastd_period: usize, fastd_matype: MaType) -> TaResult<Self> {
        Ok(Self {
            highest: RollingMaximum::new(fastk_period)?,
            lowest: RollingMinimum::new(fastk_period)?,
            fastd: MovingAverageDispatcher::new(fastd_period, fastd_matype)?,
            lookback: (fastk_period - 1).saturating_add(fastd_matype.lookback(fastd_period)),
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

    /// Feeds the average with the fast %K of one full window.
    ///
    /// It starts again with the first window after a NaN.
    #[inline(always)]
    fn average(
        &mut self,
        highest: f64,
        lowest: f64,
        close: f64,
    ) -> Option<FastStochasticOscillatorValue> {
        if highest.is_nan() || lowest.is_nan() {
            self.gap = true;
            return None;
        }
        if self.gap {
            self.gap = false;
            self.fastd.reset();
        }
        let fastk = Self::fast_k(highest, lowest, close);
        self.fastd
            .append(fastk)
            .map(|fastd| FastStochasticOscillatorValue { fastk, fastd })
    }

    /// Appends one high, low, and close bar.
    pub fn append(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
    ) -> Option<FastStochasticOscillatorValue> {
        let highest = self.highest.append(high);
        let lowest = self.lowest.append(low);
        let value = highest
            .zip(lowest)
            .and_then(|(highest, lowest)| self.average(highest, lowest, close));
        self.value = (self.highest.count() > self.lookback).then(|| value.unwrap_or(MISSING));
        self.value
    }

    /// Bulk kernel: vHGW sliding extrema are written into the final output
    /// buffers as temporary maxima/minima, then transformed in place to fast
    /// %K/%D. This avoids two full-size scratch allocations while rebuilding
    /// extrema and moving-average state exactly as scalar replay does.
    pub fn extend_slices_into(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        fastk_out: &mut Vec<f64>,
        fastd_out: &mut Vec<f64>,
    ) -> TaResult<()> {
        if high.len() != low.len() || high.len() != close.len() {
            return Err(TaError::LengthMismatch {
                expected: high.len(),
                got: low.len().min(close.len()),
            });
        }
        let n = high.len();
        let period = self.highest.period();
        let consumed = self.highest.count();
        let fastk_start = fastk_out.len();
        let fastd_start = fastd_out.len();
        self.highest.extend_slice_into(high, fastk_out);
        self.lowest.extend_slice_into(low, fastd_out);
        for index in 0..n {
            if consumed + index + 1 < period {
                continue;
            }
            let highest = fastk_out[fastk_start + index];
            let lowest = fastd_out[fastd_start + index];
            let value = self
                .average(highest, lowest, close[index])
                .unwrap_or(MISSING);
            fastk_out[fastk_start + index] = value.fastk;
            fastd_out[fastd_start + index] = value.fastd;
            if consumed + index >= self.lookback {
                self.value = Some(value);
            }
        }
        Ok(())
    }

    /// Returns the latest warmed output.
    pub fn value(&self) -> Option<FastStochasticOscillatorValue> {
        self.value
    }

    /// Restores the post-construction state while retaining allocated buffers.
    pub fn reset(&mut self) {
        self.highest.reset();
        self.lowest.reset();
        self.fastd.reset();
        self.gap = false;
        self.value = None;
    }
}
