//! Incremental Three Inside pattern recognition (CDL3INSIDE).
use crate::error::TaResult;
use crate::stream::pattern::*;
use std::collections::VecDeque;
#[derive(Clone, Copy)]
struct Candle {
    open: f64,
    close: f64,
}
impl Candle {
    fn body(self) -> f64 {
        (self.close - self.open).abs()
    }
    fn color(self) -> i32 {
        if self.close >= self.open {
            1
        } else {
            -1
        }
    }
}
/// Incremental CDL3INSIDE state.
/// Persistent Rust state or aligned output type for `CandleThreeInside`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct CandleThreeInside {
    candles: VecDeque<Candle>,
    body_long_sum: f64,
    body_short_sum: f64,
    value: Option<i32>,
}
impl Default for CandleThreeInside {
    fn default() -> Self {
        Self::new()
    }
}
impl CandleThreeInside {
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
            value: None,
        }
    }
    /// Appends OHLC data and returns a three-inside signal after warmup.
    pub fn append(&mut self, open: f64, _high: f64, _low: f64, close: f64) -> Option<i32> {
        let current = Candle { open, close };
        // Deque holds bars i-12..=i-1; bar j maps to index 12 - (i - j).
        let output = if self.candles.len() == 12 {
            let first = self.candles[10]; // bar i-2
            let second = self.candles[11]; // bar i-1
            let inside = first.body()
                > ca_realbody_scalar(BODY_LONG, self.body_long_sum, first.open, first.close)
                && second.body()
                    <= ca_realbody_scalar(
                        BODY_SHORT,
                        self.body_short_sum,
                        second.open,
                        second.close,
                    )
                && second.open.max(second.close) < first.open.max(first.close)
                && second.open.min(second.close) > first.open.min(first.close);
            let reversal =
                (first.color() == 1 && current.color() == -1 && current.close < first.open)
                    || (first.color() == -1 && current.color() == 1 && current.close > first.open);
            // Slide sums exactly like the batch loop: sum += cr(bar) - cr(bar - 10).
            self.body_long_sum += cr_realbody_scalar(first.open, first.close)
                - cr_realbody_scalar(self.candles[0].open, self.candles[0].close);
            self.body_short_sum += cr_realbody_scalar(second.open, second.close)
                - cr_realbody_scalar(self.candles[1].open, self.candles[1].close);
            Some(-((inside && reversal) as i32) * first.color() * 100)
        } else {
            // Warm-up: seed the sums exactly like the batch prologue.
            let i = self.candles.len();
            if i < 10 {
                self.body_long_sum += cr_realbody_scalar(open, close);
            }
            if (1..11).contains(&i) {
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
        let mut body_short_sum = open[1..11]
            .iter()
            .zip(&close[1..11])
            .fold(0.0, |sum, (&open, &close)| {
                sum + cr_realbody_scalar(open, close)
            });

        for ((opens, closes), out) in open
            .windows(LOOKBACK + 1)
            .zip(close.windows(LOOKBACK + 1))
            .zip(&mut output[start + LOOKBACK..])
        {
            let (first_open, first_close) = (opens[10], closes[10]);
            let (second_open, second_close) = (opens[11], closes[11]);
            let first_rose = candle_color(first_open, first_close) == 1;
            let rose = candle_color(opens[12], closes[12]) == 1;
            // `&` and not `&&`: these conditions are close to a coin toss, and a
            // branch on each costs more than all the arithmetic.
            let inside = (real_body(first_open, first_close)
                > ca_realbody_scalar(BODY_LONG, body_long_sum, first_open, first_close))
                & (real_body(second_open, second_close)
                    <= ca_realbody_scalar(BODY_SHORT, body_short_sum, second_open, second_close))
                & (second_open.max(second_close) < first_open.max(first_close))
                & (second_open.min(second_close) > first_open.min(first_close));
            let falls = inside & first_rose & !rose & (closes[12] < first_open);
            let rises = inside & !first_rose & rose & (closes[12] > first_open);
            *out = (rises as i32 - falls as i32) * 100;
            body_long_sum += cr_realbody_scalar(first_open, first_close)
                - cr_realbody_scalar(opens[0], closes[0]);
            body_short_sum += cr_realbody_scalar(second_open, second_close)
                - cr_realbody_scalar(opens[1], closes[1]);
        }

        let tail = len - LOOKBACK;
        self.candles.extend(
            open[tail..]
                .iter()
                .zip(&close[tail..])
                .map(|(&open, &close)| Candle { open, close }),
        );
        self.body_long_sum = body_long_sum;
        self.body_short_sum = body_short_sum;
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
        self.value = None;
    }
}
