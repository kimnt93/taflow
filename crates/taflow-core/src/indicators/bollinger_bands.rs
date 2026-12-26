//! Stateful Bollinger Bands.
//!
//! The selected moving-average type controls only the middle band.  As in
//! TA-Lib, both outer bands use population deviation around the rolling SMA.

use multiversion::multiversion;

use crate::error::TaResult;
use crate::indicators::RollingStandardDeviation;
use crate::ma_type::MaType;

use super::input_contract::{check_float, check_size, Infinities};
use crate::stream::{
    invalid_period, moving_average_dispatcher::MovingAverageDispatcher, StreamingIndicator, Window,
};

/// Steady-state kernel of [`BollingerBands::extend_slices_into`].
///
/// Split out so it can carry `#[multiversion]`: the loop runs a `mul_add` per
/// bar, which a portable build without runtime dispatch lowers to a libm
/// `fma()` call. `mul_add` is explicitly fused either way, so the dispatched
/// variants are bit-identical.
#[allow(unexpected_cfgs)]
#[multiversion(targets("x86_64+avx2+fma", "x86_64+avx", "x86_64+sse4.2"))]
fn bbands_steady_loop(
    inputs: &[f64],
    period: usize,
    accumulators: [&mut f64; 3],
    constants: [f64; 4],
    upper_out: &mut Vec<f64>,
    middle_out: &mut Vec<f64>,
    lower_out: &mut Vec<f64>,
) -> BollingerBandsValue {
    let [sma_sum_out, moments_sum_out, moments_sum_squares_out] = accumulators;
    let [period_f, inverse_period, deviations_up, deviations_down] = constants;
    let mut sma_sum = *sma_sum_out;
    let mut moments_sum = *moments_sum_out;
    let mut moments_sum_squares = *moments_sum_squares_out;
    let mut last = BollingerBandsValue {
        upper: f64::NAN,
        middle: f64::NAN,
        lower: f64::NAN,
    };
    for i in period..inputs.len() {
        let input = inputs[i];
        let old = inputs[i - period];
        sma_sum -= old;
        sma_sum += input;
        moments_sum += input - old;
        moments_sum_squares += (input - old).mul_add(input + old, 0.0);
        let middle = sma_sum / period_f;
        let mean = moments_sum * inverse_period;
        let variance = moments_sum_squares * inverse_period - mean * mean;
        let deviation = variance.max(0.0).sqrt();
        last = BollingerBandsValue {
            upper: middle + deviations_up * deviation,
            middle,
            lower: middle - deviations_down * deviation,
        };
        upper_out.push(last.upper);
        middle_out.push(last.middle);
        lower_out.push(last.lower);
    }
    *sma_sum_out = sma_sum;
    *moments_sum_out = moments_sum;
    *moments_sum_squares_out = moments_sum_squares;
    last
}

/// One aligned upper, middle, and lower Bollinger Bands observation.
#[derive(Debug, Clone, Copy, PartialEq)]
/// Persistent Rust state or aligned output type for `BollingerBandsValue`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct BollingerBandsValue {
    pub upper: f64,
    pub middle: f64,
    pub lower: f64,
}

/// Shared-ring middle + deviation state for the default SMA matype.
///
/// BBANDS with an SMA middle band previously pushed every input into two
/// parallel rings (the SMA's window and the deviation moments' window).
/// This variant keeps ONE ring plus both scalar accumulator sets, using
/// exactly the arithmetic each component used before:
/// * SMA sum: `sum -= old; sum += input;` and `sum / period as f64`.
/// * Moments: `sum += input - old` / `(input-old).mul_add(input+old, 0.0)`
///   when full, `sum += input` / `input.mul_add(input, sum_squares)` while
///   warming, then `sum_squares/p - mean²` and `.max(0.0).sqrt() * nbdev`
///   with `nbdev = 1.0` (an exact identity, so the multiply is dropped).
struct SharedSmaCore {
    period: usize,
    inverse_period: f64,
    window: Window,
    sma_sum: f64,
    moments_sum: f64,
    moments_sum_squares: f64,
}

impl SharedSmaCore {
    fn new(period: usize) -> TaResult<Self> {
        if period < 2 {
            return Err(invalid_period("timeperiod", period, 2));
        }
        Ok(Self {
            period,
            inverse_period: 1.0 / period as f64,
            window: Window::new(period)?,
            sma_sum: 0.0,
            moments_sum: 0.0,
            moments_sum_squares: 0.0,
        })
    }

    /// One shared push; returns `(middle, deviation)` once warm.
    #[inline]
    fn append(&mut self, input: f64) -> Option<(f64, f64)> {
        let evicted = self.window.push(input);
        if let Some(old) = evicted {
            self.sma_sum -= old;
            self.sma_sum += input;
            self.moments_sum += input - old;
            self.moments_sum_squares += (input - old).mul_add(input + old, 0.0);
        } else {
            self.sma_sum += input;
            self.moments_sum += input;
            self.moments_sum_squares = input.mul_add(input, self.moments_sum_squares);
        }
        self.window.is_full().then(|| self.outputs())
    }

    #[inline]
    fn outputs(&self) -> (f64, f64) {
        let middle = self.sma_sum / self.period as f64;
        let mean = self.moments_sum * self.inverse_period;
        let variance = self.moments_sum_squares * self.inverse_period - mean * mean;
        (middle, variance.max(0.0).sqrt())
    }

    fn reset(&mut self) {
        self.window.clear();
        self.sma_sum = 0.0;
        self.moments_sum = 0.0;
        self.moments_sum_squares = 0.0;
    }
}

enum BollingerBandsCore {
    /// Default SMA middle band: one shared ring for mean and moments (M4).
    Sma(SharedSmaCore),
    /// Any other matype: dispatched MA plus a separate deviation state.
    Dispatch {
        middle: Box<MovingAverageDispatcher>,
        deviation: RollingStandardDeviation,
    },
}

/// Incremental Bollinger Bands with constant per-bar work.
/// Persistent Rust state or aligned output type for `BollingerBands`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct BollingerBands {
    core: BollingerBandsCore,
    deviations_up: f64,
    deviations_down: f64,
    value: Option<BollingerBandsValue>,
}

impl BollingerBands {
    /// Creates a BBANDS state for a period of at least two bars.
    pub fn new(
        period: usize,
        deviations_up: f64,
        deviations_down: f64,
        ma_type: MaType,
    ) -> TaResult<Self> {
        check_size("period", period)?;
        check_float("deviations_up", deviations_up, Infinities::Both)?;
        check_float("deviations_down", deviations_down, Infinities::Both)?;
        let core = if matches!(ma_type, MaType::SimpleMovingAverage) {
            BollingerBandsCore::Sma(SharedSmaCore::new(period)?)
        } else {
            BollingerBandsCore::Dispatch {
                middle: Box::new(MovingAverageDispatcher::new(period, ma_type)?),
                deviation: RollingStandardDeviation::new(period, 1.0)?,
            }
        };
        Ok(Self {
            core,
            deviations_up,
            deviations_down,
            value: None,
        })
    }

    #[inline]
    fn bands(&self, middle: f64, deviation: f64) -> BollingerBandsValue {
        BollingerBandsValue {
            upper: middle + self.deviations_up * deviation,
            middle,
            lower: middle - self.deviations_down * deviation,
        }
    }

    /// Bulk kernel: O(1) add/evict recurrences over the shared ring's sums,
    /// indexing the input slice directly (SMA matype); other matypes run the
    /// bulk kernels of their average and of the deviation. Bit-identical to
    /// [`Self::append`] in outputs and post-run streaming state.
    pub fn extend_slices_into(
        &mut self,
        inputs: &[f64],
        upper_out: &mut Vec<f64>,
        middle_out: &mut Vec<f64>,
        lower_out: &mut Vec<f64>,
    ) {
        let n = inputs.len();
        upper_out.reserve(n);
        middle_out.reserve(n);
        lower_out.reserve(n);
        let push = |value: Option<BollingerBandsValue>,
                    upper_out: &mut Vec<f64>,
                    middle_out: &mut Vec<f64>,
                    lower_out: &mut Vec<f64>| match value {
            Some(value) => {
                upper_out.push(value.upper);
                middle_out.push(value.middle);
                lower_out.push(value.lower);
            }
            None => {
                upper_out.push(f64::NAN);
                middle_out.push(f64::NAN);
                lower_out.push(f64::NAN);
            }
        };
        let period = match &mut self.core {
            BollingerBandsCore::Sma(core) => core.period,
            BollingerBandsCore::Dispatch { middle, deviation } => {
                if n == 0 {
                    return;
                }
                // Drive each configured state through its monomorphic bulk
                // kernel. `upper_out` temporarily receives deviation values,
                // then is transformed in place, avoiding an O(n) scratch Vec.
                let start = upper_out.len();
                debug_assert_eq!(middle_out.len(), start);
                debug_assert_eq!(lower_out.len(), start);
                middle.extend_slice_into(inputs, middle_out);
                // A row needs both parts, and only the MESA average can have a
                // result before the deviation. The warm-up decides, because a
                // later result of the deviation may be NaN.
                let mut fed = 0;
                if matches!(**middle, MovingAverageDispatcher::MesaAdaptive(_)) {
                    while fed < n && deviation.value().is_none() {
                        let result = deviation.append(inputs[fed]);
                        if result.is_none() {
                            middle_out[start + fed] = f64::NAN;
                        }
                        upper_out.push(result.unwrap_or(f64::NAN));
                        fed += 1;
                    }
                }
                deviation.extend_slice_into(&inputs[fed..], upper_out);
                lower_out.reserve(n);
                let deviations_up = self.deviations_up;
                let deviations_down = self.deviations_down;
                let last_deviation = upper_out[start + n - 1];
                for index in start..start + n {
                    let middle = middle_out[index];
                    let deviation = upper_out[index];
                    upper_out[index] = middle + deviations_up * deviation;
                    lower_out.push(middle - deviations_down * deviation);
                }
                self.value = if middle.is_warm() && deviation.value().is_some() {
                    let middle = middle_out[start + n - 1];
                    Some(BollingerBandsValue {
                        upper: upper_out[start + n - 1],
                        middle,
                        lower: middle - deviations_down * last_deviation,
                    })
                } else {
                    None
                };
                return;
            }
        };
        // Warm-up prologue: after `period` appends the shared ring holds
        // exactly `inputs[..period]`, regardless of prior state.
        let prologue = n.min(period);
        for &input in &inputs[..prologue] {
            let value = self.append(input);
            push(value, upper_out, middle_out, lower_out);
        }
        if n <= period {
            return;
        }
        let BollingerBandsCore::Sma(core) = &mut self.core else {
            unreachable!("SMA period resolved above");
        };
        // Steady loop: same accumulate/evict arithmetic as the shared-ring
        // append, with the evicted element read from the input slice.
        let mut sma_sum = core.sma_sum;
        let mut moments_sum = core.moments_sum;
        let mut moments_sum_squares = core.moments_sum_squares;
        let period_f = core.period as f64;
        let inverse_period = core.inverse_period;
        let (deviations_up, deviations_down) = (self.deviations_up, self.deviations_down);
        let last = bbands_steady_loop(
            inputs,
            period,
            [&mut sma_sum, &mut moments_sum, &mut moments_sum_squares],
            [period_f, inverse_period, deviations_up, deviations_down],
            upper_out,
            middle_out,
            lower_out,
        );
        core.sma_sum = sma_sum;
        core.moments_sum = moments_sum;
        core.moments_sum_squares = moments_sum_squares;
        // Rebuild the ring so subsequent appends continue bit-identically.
        core.window.clear();
        for &input in &inputs[n - period..] {
            core.window.push(input);
        }
        self.value = Some(last);
    }
}

impl StreamingIndicator for BollingerBands {
    type Output = BollingerBandsValue;

    fn append(&mut self, input: f64) -> Option<BollingerBandsValue> {
        let outputs = match &mut self.core {
            BollingerBandsCore::Sma(core) => core.append(input),
            BollingerBandsCore::Dispatch { middle, deviation } => {
                let middle = middle.append(input);
                let deviation = deviation.append(input);
                middle.zip(deviation)
            }
        };
        self.value = outputs.map(|(middle, deviation)| self.bands(middle, deviation));
        self.value
    }

    fn value(&self) -> Option<BollingerBandsValue> {
        self.value
    }

    fn reset(&mut self) {
        match &mut self.core {
            BollingerBandsCore::Sma(core) => core.reset(),
            BollingerBandsCore::Dispatch { middle, deviation } => {
                middle.reset();
                deviation.reset();
            }
        }
        self.value = None;
    }
}
