//! Incremental Hammer candlestick recognition (CDLHAMMER).

use std::collections::VecDeque;

use crate::error::TaResult;
use crate::stream::pattern::*;
/// Incremental CDLHAMMER state using TA-Lib's body, range, and near windows.
/// Persistent Rust state or aligned output type for `CandleHammer`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
#[derive(Clone, Copy)]
struct Candle {
    o: f64,
    h: f64,
    l: f64,
    c: f64,
}
pub struct CandleHammer {
    candles: VecDeque<Candle>,
    body_sum: f64,
    shadow_vs_sum: f64,
    near_sum: f64,
    value: Option<i32>,
}
impl Default for CandleHammer {
    fn default() -> Self {
        Self::new()
    }
}

impl CandleHammer {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new() -> Self {
        Self {
            candles: VecDeque::with_capacity(11),
            body_sum: 0.0,
            shadow_vs_sum: 0.0,
            near_sum: 0.0,
            value: None,
        }
    }
    /// Appends OHLC data and returns +100 for a hammer after warmup.
    pub fn append(&mut self, open: f64, high: f64, low: f64, close: f64) -> Option<i32> {
        let cur = Candle {
            o: open,
            h: high,
            l: low,
            c: close,
        };
        let body = (close - open).abs();
        // Deque holds bars i-11..=i-1; bar j maps to index 11 - (i - j).
        let output = if self.candles.len() == 11 {
            let prev = self.candles[10]; // bar i-1
            let short_body = body < ca_realbody_scalar(BODY_SHORT, self.body_sum, open, close);
            let long_lower = open.min(close) - low > body;
            let short_upper = high - open.max(close)
                < ca_highlow_scalar(SHADOW_VERY_SHORT, self.shadow_vs_sum, high, low);
            let near_low =
                open.min(close) <= prev.l + ca_highlow_scalar(NEAR, self.near_sum, prev.h, prev.l);
            // Slide sums exactly like the batch loop: sum += cr(bar) - cr(bar - period).
            self.body_sum += cr_realbody_scalar(open, close)
                - cr_realbody_scalar(self.candles[1].o, self.candles[1].c);
            self.shadow_vs_sum += cr_highlow_scalar(high, low)
                - cr_highlow_scalar(self.candles[1].h, self.candles[1].l);
            self.near_sum += cr_highlow_scalar(prev.h, prev.l)
                - cr_highlow_scalar(self.candles[5].h, self.candles[5].l);
            Some((short_body && long_lower && short_upper && near_low) as i32 * 100)
        } else {
            // Warm-up: seed the sums exactly like the batch prologue.
            let i = self.candles.len();
            if (1..11).contains(&i) {
                self.body_sum += cr_realbody_scalar(open, close);
                self.shadow_vs_sum += cr_highlow_scalar(high, low);
            }
            if (5..10).contains(&i) {
                self.near_sum += cr_highlow_scalar(high, low);
            }
            None
        };
        if self.candles.len() == 11 {
            self.candles.pop_front();
        }
        self.candles.push_back(cur);
        self.value = output;
        output
    }
    /// Bulk-append aligned OHLC slices, pushing one score per bar into `output`.
    ///
    /// From a pristine state this runs directly over the slices and keeps the
    /// rolling sums as the loop left them: a sum built again from the last bars
    /// has other last bits, and forgets a NaN or a huge range before them. A
    /// non-pristine state falls back to the per-bar loop. Either route is
    /// bit-identical to calling `append` once per bar (warm-up `None` becomes
    /// `0`, matching the batch prologue).
    ///
    /// # Parameters
    ///
    /// * `open`, `high`, `low`, `close` - Equal-length chronological OHLC series.
    /// * `output` - Destination the aligned scores are appended to.
    ///
    /// # Returns
    ///
    /// `Ok(())`, or a validation error when the inputs are not aligned.
    pub fn extend_slices_into(
        &mut self,
        open: &[f64],
        high: &[f64],
        low: &[f64],
        close: &[f64],
        output: &mut Vec<i32>,
    ) -> TaResult<()> {
        let len = validate_ohlc(open, high, low, close)?;
        output.reserve(len);
        const LOOKBACK: usize = 11;
        if !self.candles.is_empty() || len <= LOOKBACK {
            for i in 0..len {
                output.push(self.append(open[i], high[i], low[i], close[i]).unwrap_or(0));
            }
            return Ok(());
        }

        let start = output.len();
        output.resize(start + len, 0);
        let mut body_sum = open[1..11]
            .iter()
            .zip(&close[1..11])
            .fold(0.0, |sum, (&open, &close)| {
                sum + cr_realbody_scalar(open, close)
            });
        let mut shadow_vs_sum = high[1..11]
            .iter()
            .zip(&low[1..11])
            .fold(0.0, |sum, (&high, &low)| sum + cr_highlow_scalar(high, low));
        let mut near_sum = high[5..10]
            .iter()
            .zip(&low[5..10])
            .fold(0.0, |sum, (&high, &low)| sum + cr_highlow_scalar(high, low));

        for ((((opens, highs), lows), closes), out) in open
            .windows(LOOKBACK + 1)
            .zip(high.windows(LOOKBACK + 1))
            .zip(low.windows(LOOKBACK + 1))
            .zip(close.windows(LOOKBACK + 1))
            .zip(&mut output[start + LOOKBACK..])
        {
            let (o, h, l, c) = (opens[11], highs[11], lows[11], closes[11]);
            let body = real_body(o, c);
            let near = lows[10] + ca_highlow_scalar(NEAR, near_sum, highs[10], lows[10]);
            *out = (body < ca_realbody_scalar(BODY_SHORT, body_sum, o, c)
                && lower_shadow(o, l, c) > body
                && upper_shadow(o, h, c)
                    < ca_highlow_scalar(SHADOW_VERY_SHORT, shadow_vs_sum, h, l)
                && o.min(c) <= near) as i32
                * 100;
            body_sum += body - cr_realbody_scalar(opens[1], closes[1]);
            shadow_vs_sum += cr_highlow_scalar(h, l) - cr_highlow_scalar(highs[1], lows[1]);
            near_sum +=
                cr_highlow_scalar(highs[10], lows[10]) - cr_highlow_scalar(highs[5], lows[5]);
        }

        let tail = len - LOOKBACK;
        self.candles.extend(
            open[tail..]
                .iter()
                .zip(&high[tail..])
                .zip(&low[tail..])
                .zip(&close[tail..])
                .map(|(((&o, &h), &l), &c)| Candle { o, h, l, c }),
        );
        self.body_sum = body_sum;
        self.shadow_vs_sum = shadow_vs_sum;
        self.near_sum = near_sum;
        self.value = output.last().copied();
        Ok(())
    }

    /// Computes or updates `value` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn value(&self) -> Option<i32> {
        self.value
    }
    /// Reset the persistent state and clear the latest value.
    pub fn reset(&mut self) {
        self.candles.clear();
        self.body_sum = 0.0;
        self.shadow_vs_sum = 0.0;
        self.near_sum = 0.0;
        self.value = None;
    }
}
