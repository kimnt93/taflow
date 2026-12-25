//! Incremental Plus Directional Indicator (+DI).
use super::input_contract::{check_lengths, check_size};
use crate::error::TaResult;
use crate::stream::directional::DirectionalMovement;

/// Persistent Rust state or aligned output type for `PlusDirectionalIndicator`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct PlusDirectionalIndicator {
    directional: DirectionalMovement,
    value: Option<f64>,
}
impl PlusDirectionalIndicator {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new(period: usize) -> TaResult<Self> {
        check_size("timeperiod", period)?;
        Ok(Self {
            directional: DirectionalMovement::new(period)?,
            value: None,
        })
    }
    /// Computes or updates `append` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn append(&mut self, high: f64, low: f64, close: f64) -> Option<f64> {
        let scale = self.directional.indicator_scale();
        self.value = self
            .directional
            .append(high, low, close)
            .map(|v| DirectionalMovement::indicator(scale, v.plus_dm, v.true_range));
        self.value
    }
    /// Bulk kernel: once warm, advances the Wilder-smoothed TR/+DM/-DM
    /// recurrences in one loop with the scalar states held in locals, writing
    /// NaN during warm-up. Bit-identical to per-bar [`Self::append`] in
    /// outputs and post-run streaming state.
    ///
    /// Inputs of different length are refused, and nothing changes.
    pub fn try_extend_slices_into(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        output: &mut Vec<f64>,
    ) -> TaResult<()> {
        let len = high.len();
        check_lengths(len, [low.len(), close.len()])?;
        output.reserve(len);
        let mut index = 0;
        // Warm-up prologue: per-bar appends until the Wilder sums are seeded.
        while index < len && self.value.is_none() {
            output.push(
                self.append(high[index], low[index], close[index])
                    .unwrap_or(f64::NAN),
            );
            index += 1;
        }
        if index == len {
            return Ok(());
        }

        let pf = self.directional.period_f;
        let scale = self.directional.indicator_scale();
        let (mut previous_high, mut previous_low, mut previous_close) = self
            .directional
            .previous
            .expect("warm directional state has a previous bar");
        let mut smoothed_tr = self.directional.true_range;
        let mut smoothed_pdm = self.directional.plus_dm;
        let mut smoothed_mdm = self.directional.minus_dm;
        let mut last = f64::NAN;
        for bar in index..len {
            let (high, low, close) = (high[bar], low[bar], close[bar]);
            let true_range = (high - low)
                .max((high - previous_close).abs())
                .max((low - previous_close).abs());
            let up = high - previous_high;
            let down = previous_low - low;
            let plus_dm = if up > down && up > 0.0 { up } else { 0.0 };
            let minus_dm = if down > up && down > 0.0 { down } else { 0.0 };
            previous_high = high;
            previous_low = low;
            previous_close = close;

            smoothed_tr = smoothed_tr - smoothed_tr / pf + true_range;
            smoothed_pdm = smoothed_pdm - smoothed_pdm / pf + plus_dm;
            smoothed_mdm = smoothed_mdm - smoothed_mdm / pf + minus_dm;
            last = DirectionalMovement::indicator(scale, smoothed_pdm, smoothed_tr);
            output.push(last);
        }

        self.directional.previous = Some((previous_high, previous_low, previous_close));
        self.directional.true_range = smoothed_tr;
        self.directional.plus_dm = smoothed_pdm;
        self.directional.minus_dm = smoothed_mdm;
        self.directional.index += len - index;
        self.value = Some(last);
        Ok(())
    }

    /// Cuts the inputs to the shortest one and forwards them, as version 0.1 did.
    #[deprecated(
        since = "0.2.0",
        note = "use `try_extend_slices_into`, which refuses inputs of different length"
    )]
    pub fn extend_slices_into(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        output: &mut Vec<f64>,
    ) {
        let len = high.len().min(low.len()).min(close.len());
        self.try_extend_slices_into(&high[..len], &low[..len], &close[..len], output)
            .expect("the inputs are cut to one length");
    }

    /// Computes or updates `value` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn value(&self) -> Option<f64> {
        self.value
    }
    /// Reset the persistent state and clear the latest value.
    pub fn reset(&mut self) {
        self.directional.reset();
        self.value = None;
    }
}
