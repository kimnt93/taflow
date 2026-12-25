//! Incremental Three Stars In The South recognition (CDL3STARSINSOUTH).
use crate::error::TaResult;
use crate::stream::pattern::*;
use std::collections::VecDeque;
#[derive(Clone, Copy)]
struct Candle {
    open: f64,
    high: f64,
    low: f64,
    close: f64,
}
impl Candle {
    fn body(self) -> f64 {
        (self.close - self.open).abs()
    }
    fn lower(self) -> f64 {
        self.open.min(self.close) - self.low
    }
    fn upper(self) -> f64 {
        self.high - self.open.max(self.close)
    }
    fn black(self) -> bool {
        self.close < self.open
    }
}
/// Incremental CDL3STARSINSOUTH state.
/// Persistent Rust state or aligned output type for `CandleThreeStarsInSouth`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct CandleThreeStarsInSouth {
    candles: VecDeque<Candle>,
    body_long_sum: f64,
    body_short_sum: f64,
    shadow_vs_sum: f64,
    value: Option<i32>,
}
impl Default for CandleThreeStarsInSouth {
    fn default() -> Self {
        Self::new()
    }
}
impl CandleThreeStarsInSouth {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new() -> Self {
        Self {
            candles: VecDeque::with_capacity(12),
            body_long_sum: 0.0,
            body_short_sum: 0.0,
            shadow_vs_sum: 0.0,
            value: None,
        }
    }
    /// Computes or updates `append` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn append(&mut self, open: f64, high: f64, low: f64, close: f64) -> Option<i32> {
        let current = Candle {
            open,
            high,
            low,
            close,
        };
        // Deque holds bars i-12..=i-1; bar j maps to index 12 - (i - j).
        let output = if self.candles.len() == 12 {
            let first = self.candles[10]; // bar i-2
            let second = self.candles[11]; // bar i-1
            let shadow_vs = ca_highlow_scalar(SHADOW_VERY_SHORT, self.shadow_vs_sum, high, low);
            let pattern = first.black()
                && second.black()
                && current.black()
                && first.body()
                    > ca_realbody_scalar(BODY_LONG, self.body_long_sum, first.open, first.close)
                && first.lower() > first.body()
                && second.open.min(second.close) > first.open.min(first.close)
                && second.open.max(second.close) < first.open.max(first.close)
                && second.low < first.low
                && current.body()
                    < ca_realbody_scalar(BODY_SHORT, self.body_short_sum, open, close)
                && current.upper() < shadow_vs
                && current.lower() < shadow_vs
                && current.low > second.low
                && current.high < second.high;
            // Slide sums exactly like the batch loop: sum += cr(bar) - cr(bar - 10).
            self.body_long_sum += cr_realbody_scalar(first.open, first.close)
                - cr_realbody_scalar(self.candles[0].open, self.candles[0].close);
            self.shadow_vs_sum += cr_highlow_scalar(high, low)
                - cr_highlow_scalar(self.candles[2].high, self.candles[2].low);
            self.body_short_sum += cr_realbody_scalar(open, close)
                - cr_realbody_scalar(self.candles[2].open, self.candles[2].close);
            Some((pattern as i32) * 100)
        } else {
            // Warm-up: seed the sums exactly like the batch prologue.
            let i = self.candles.len();
            if i < 10 {
                self.body_long_sum += cr_realbody_scalar(open, close);
            }
            if (2..12).contains(&i) {
                self.shadow_vs_sum += cr_highlow_scalar(high, low);
                self.body_short_sum += cr_realbody_scalar(open, close);
            }
            None
        };
        if self.candles.len() == 12 {
            self.candles.pop_front();
        }
        self.candles.push_back(current);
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
        const LOOKBACK: usize = 12;
        if !self.candles.is_empty() || len <= LOOKBACK {
            for i in 0..len {
                output.push(self.append(open[i], high[i], low[i], close[i]).unwrap_or(0));
            }
            return Ok(());
        }

        let start = output.len();
        output.resize(start + len, 0);
        let mut body_long_sum = open[0..10]
            .iter()
            .zip(&close[0..10])
            .fold(0.0, |sum, (&open, &close)| {
                sum + cr_realbody_scalar(open, close)
            });
        let mut body_short_sum = open[2..12]
            .iter()
            .zip(&close[2..12])
            .fold(0.0, |sum, (&open, &close)| {
                sum + cr_realbody_scalar(open, close)
            });
        let mut shadow_vs_sum = high[2..12]
            .iter()
            .zip(&low[2..12])
            .fold(0.0, |sum, (&high, &low)| sum + cr_highlow_scalar(high, low));

        for ((((opens, highs), lows), closes), out) in open
            .windows(LOOKBACK + 1)
            .zip(high.windows(LOOKBACK + 1))
            .zip(low.windows(LOOKBACK + 1))
            .zip(close.windows(LOOKBACK + 1))
            .zip(&mut output[start + LOOKBACK..])
        {
            let (o, h, l, c) = (opens[12], highs[12], lows[12], closes[12]);
            let first_body = real_body(opens[10], closes[10]);
            let shadow = ca_highlow_scalar(SHADOW_VERY_SHORT, shadow_vs_sum, h, l);
            *out = (candle_color(opens[10], closes[10]) == -1
                && candle_color(opens[11], closes[11]) == -1
                && candle_color(o, c) == -1
                // First: a long body and a long lower shadow.
                && first_body > ca_realbody_scalar(BODY_LONG, body_long_sum, opens[10], closes[10])
                && lower_shadow(opens[10], lows[10], closes[10]) > first_body
                // Second: its body inside the first one, and a lower low.
                && opens[11].min(closes[11]) > opens[10].min(closes[10])
                && opens[11].max(closes[11]) < opens[10].max(closes[10])
                && lows[11] < lows[10]
                // Third: short, almost no shadows, inside the range of the second.
                && real_body(o, c) < ca_realbody_scalar(BODY_SHORT, body_short_sum, o, c)
                && upper_shadow(o, h, c) < shadow
                && lower_shadow(o, l, c) < shadow
                && l > lows[11]
                && h < highs[11]) as i32
                * 100;
            body_long_sum +=
                cr_realbody_scalar(opens[10], closes[10]) - cr_realbody_scalar(opens[0], closes[0]);
            body_short_sum += cr_realbody_scalar(o, c) - cr_realbody_scalar(opens[2], closes[2]);
            shadow_vs_sum += cr_highlow_scalar(h, l) - cr_highlow_scalar(highs[2], lows[2]);
        }

        let tail = len - LOOKBACK;
        self.candles.extend(
            open[tail..]
                .iter()
                .zip(&high[tail..])
                .zip(&low[tail..])
                .zip(&close[tail..])
                .map(|(((&open, &high), &low), &close)| Candle {
                    open,
                    high,
                    low,
                    close,
                }),
        );
        self.body_long_sum = body_long_sum;
        self.body_short_sum = body_short_sum;
        self.shadow_vs_sum = shadow_vs_sum;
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
        self.body_long_sum = 0.0;
        self.body_short_sum = 0.0;
        self.shadow_vs_sum = 0.0;
        self.value = None;
    }
}
