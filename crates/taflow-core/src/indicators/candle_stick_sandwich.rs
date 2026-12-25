//! Incremental Stick Sandwich recognition (CDLSTICKSANDWICH).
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
    fn color(self) -> i32 {
        if self.close >= self.open {
            1
        } else {
            -1
        }
    }
}
/// Incremental CDLSTICKSANDWICH state.
/// Persistent Rust state or aligned output type for `CandleStickSandwich`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct CandleStickSandwich {
    candles: VecDeque<Candle>,
    equal_sum: f64,
    value: Option<i32>,
}
impl Default for CandleStickSandwich {
    fn default() -> Self {
        Self::new()
    }
}
impl CandleStickSandwich {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new() -> Self {
        Self {
            candles: VecDeque::with_capacity(7),
            equal_sum: 0.0,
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
        // Deque holds bars i-7..=i-1; bar j maps to index 7 - (i - j).
        let output = if self.candles.len() == 7 {
            let first = self.candles[5]; // bar i-2
            let second = self.candles[6]; // bar i-1
            let equal = ca_highlow_scalar(EQUAL, self.equal_sum, first.high, first.low);
            // Slide the sum exactly like the batch loop: sum += cr(bar) - cr(bar - 5).
            self.equal_sum += cr_highlow_scalar(first.high, first.low)
                - cr_highlow_scalar(self.candles[0].high, self.candles[0].low);
            Some(
                ((first.color() == -1
                    && second.color() == 1
                    && current.color() == -1
                    && second.low > first.close
                    && (close - first.close).abs() <= equal) as i32)
                    * 100,
            )
        } else {
            // Warm-up: seed the sum exactly like the batch prologue.
            if self.candles.len() < 5 {
                self.equal_sum += cr_highlow_scalar(high, low);
            }
            None
        };
        if self.candles.len() == 7 {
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
        const LOOKBACK: usize = 7;
        if !self.candles.is_empty() || len <= LOOKBACK {
            for i in 0..len {
                output.push(self.append(open[i], high[i], low[i], close[i]).unwrap_or(0));
            }
            return Ok(());
        }

        let start = output.len();
        output.resize(start + len, 0);
        let mut equal_sum = high[0..5]
            .iter()
            .zip(&low[0..5])
            .fold(0.0, |sum, (&high, &low)| sum + cr_highlow_scalar(high, low));

        for ((((opens, highs), lows), closes), out) in open
            .windows(LOOKBACK + 1)
            .zip(high.windows(LOOKBACK + 1))
            .zip(low.windows(LOOKBACK + 1))
            .zip(close.windows(LOOKBACK + 1))
            .zip(&mut output[start + LOOKBACK..])
        {
            // `&` and not `&&`: these conditions are close to a coin toss, and a
            // branch on each costs more than all the arithmetic.
            *out = ((candle_color(opens[5], closes[5]) == -1)
                & (candle_color(opens[6], closes[6]) == 1)
                & (candle_color(opens[7], closes[7]) == -1)
                & (lows[6] > closes[5])
                & ((closes[7] - closes[5]).abs()
                    <= ca_highlow_scalar(EQUAL, equal_sum, highs[5], lows[5])))
                as i32
                * 100;
            equal_sum +=
                cr_highlow_scalar(highs[5], lows[5]) - cr_highlow_scalar(highs[0], lows[0]);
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
        self.equal_sum = equal_sum;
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
        self.equal_sum = 0.0;
        self.value = None;
    }
}
