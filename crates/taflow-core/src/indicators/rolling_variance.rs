//! Stateful TA-Lib-order rolling population variance.

use super::input_contract::{check_float, check_size, Infinities};
use crate::error::TaResult;
use crate::stream::{StreamingIndicator, Window};

/// Stateful population variance. TA-Lib accepts but ignores `nbdev` for VAR.
///
/// Sliding population moments in **TA-Lib's exact accumulation order**.
///
/// `TA_INT_VAR` adds the incoming bar to `periodTotal1`/`periodTotal2`, emits
/// `mean2 - mean1²` (both means obtained by *division* by the period), and only
/// then subtracts the trailing bar. Reproducing that order — rather than the
/// algebraically equivalent fused `sum += new - old` / `(new-old)(new+old)`
/// recurrence with a precomputed reciprocal — makes VAR and STDDEV **bitwise**
/// equal to TA-Lib over a 100k-bar AR(1) price series at every period measured
/// (5/14/30), instead of merely close to it.
///
/// This matters because TA-Lib's own sliding sums drift away from a fresh
/// per-window recomputation (measured: 1.8e-9 for VAR, 3.7e-9 for STDDEV at
/// p=5 over 100k bars — enough to break the `rtol=1e-8, atol=1e-10` oracle
/// gate on low-variance windows). A periodic reseed of our sums would push
/// *our* result towards the true value and therefore **away** from the oracle,
/// making the mismatch worse; matching the oracle's arithmetic removes it
/// entirely. Same reasoning as the verbatim `TA_CORREL` formula in
/// `stream/rolling_statistics.rs`.
///
/// Because the trailing value is subtracted after the emit, the resting
/// invariant is "`sum`/`sum_squares` cover the `period - 1` most recent
/// inputs", so the retained ring only needs `period - 1` slots and its
/// eviction *is* the trailing value TA-Lib reads through `trailingIdx`.
///
/// Note: no `mul_add` here — TA-Lib uses a plain multiply followed by a
/// separate add, and fusing them changes the low bits.
#[derive(Debug, Clone)]
/// Persistent Rust state or aligned output type for `RollingVariance`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct RollingVariance {
    period: usize,
    period_f: f64,
    window: Window,
    sum: f64,
    sum_squares: f64,
    value: Option<f64>,
}

impl RollingVariance {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new(period: usize, _nbdev: f64) -> TaResult<Self> {
        if period < 2 {
            return Err(crate::stream::invalid_period("timeperiod", period, 2));
        }
        check_size("timeperiod", period)?;
        check_float("nbdev", _nbdev, Infinities::Both)?;
        Ok(Self {
            period,
            period_f: period as f64,
            window: Window::new(period - 1)?,
            sum: 0.0,
            sum_squares: 0.0,
            value: None,
        })
    }
}

impl StreamingIndicator for RollingVariance {
    type Output = f64;

    /// Bulk kernel preserving TA-Lib's add/emit/subtract statement order.
    fn extend_slice_into(&mut self, inputs: &[f64], output: &mut Vec<f64>) {
        let n = inputs.len();
        if n == 0 {
            return;
        }
        let trailing = self.period - 1;
        let start = output.len();
        output.resize(start + n, f64::NAN);

        let prologue = n.min(trailing);
        for index in 0..prologue {
            output[start + index] = self.append(inputs[index]).unwrap_or(f64::NAN);
        }
        if n <= trailing {
            return;
        }

        let mut sum = self.sum;
        let mut sum_squares = self.sum_squares;
        let period_f = self.period_f;
        let mut last = None;
        for index in trailing..n {
            let input = inputs[index];
            sum += input;
            sum_squares += input * input;
            let mean1 = sum / period_f;
            let mean2 = sum_squares / period_f;
            let variance = mean2 - mean1 * mean1;
            output[start + index] = variance;
            last = Some(variance);
            let old = inputs[index - trailing];
            sum -= old;
            sum_squares -= old * old;
        }

        self.sum = sum;
        self.sum_squares = sum_squares;
        self.window.clear();
        for &input in &inputs[n - trailing..] {
            self.window.push(input);
        }
        self.value = last;
    }

    fn append(&mut self, input: f64) -> Option<f64> {
        self.sum += input;
        self.sum_squares += input * input;
        self.value = self.window.is_full().then(|| {
            let mean1 = self.sum / self.period_f;
            let mean2 = self.sum_squares / self.period_f;
            mean2 - mean1 * mean1
        });
        if let Some(old) = self.window.push(input) {
            self.sum -= old;
            self.sum_squares -= old * old;
        }
        self.value
    }

    fn value(&self) -> Option<f64> {
        self.value
    }

    fn reset(&mut self) {
        self.window.clear();
        self.sum = 0.0;
        self.sum_squares = 0.0;
        self.value = None;
    }
}
