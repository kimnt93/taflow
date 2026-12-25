//! Internal state dispatcher for TA-Lib-compatible moving-average types.
//!
//! This keeps consumers such as APO and PPO independent of the concrete
//! moving-average implementation while preserving each type's own warm-up.

use crate::error::TaResult;
use crate::indicators::MesaAdaptiveMovingAverage;
use crate::ma_type::MaType;

use super::{
    DoubleExponentialMovingAverage, ExponentialMovingAverage, KaufmanAdaptiveMovingAverage,
    SimpleMovingAverage, StreamingIndicator, TriangularMovingAverage, TripleExponentialAverage,
    TripleExponentialMovingAverage, WeightedMovingAverage,
};

pub(crate) enum MovingAverageDispatcher {
    Simple(SimpleMovingAverage),
    Exponential(ExponentialMovingAverage),
    Weighted(WeightedMovingAverage),
    DoubleExponential(DoubleExponentialMovingAverage),
    TripleExponential(TripleExponentialMovingAverage),
    Triangular(TriangularMovingAverage),
    KaufmanAdaptive(KaufmanAdaptiveMovingAverage),
    MesaAdaptive(MesaAdaptiveMovingAverage),
    TillsonTripleExponential(TripleExponentialAverage),
}

impl MovingAverageDispatcher {
    pub(crate) fn new(period: usize, ma_type: MaType) -> TaResult<Self> {
        if period == 1 {
            return Ok(Self::Simple(SimpleMovingAverage::new(1)?));
        }
        Ok(match ma_type {
            MaType::SimpleMovingAverage => Self::Simple(SimpleMovingAverage::new(period)?),
            MaType::ExponentialMovingAverage => {
                Self::Exponential(ExponentialMovingAverage::new(period)?)
            }
            MaType::WeightedMovingAverage => Self::Weighted(WeightedMovingAverage::new(period)?),
            MaType::DoubleExponentialMovingAverage => {
                Self::DoubleExponential(DoubleExponentialMovingAverage::new(period)?)
            }
            MaType::TripleExponentialMovingAverage => {
                Self::TripleExponential(TripleExponentialMovingAverage::new(period)?)
            }
            MaType::TriangularMovingAverage => {
                Self::Triangular(TriangularMovingAverage::new(period)?)
            }
            MaType::KaufmanAdaptiveMovingAverage => {
                Self::KaufmanAdaptive(KaufmanAdaptiveMovingAverage::new(period)?)
            }
            MaType::MesaAdaptiveMovingAverage => {
                Self::MesaAdaptive(MesaAdaptiveMovingAverage::new(0.5, 0.05)?)
            }
            MaType::TripleExponentialAverage => {
                Self::TillsonTripleExponential(TripleExponentialAverage::new(period, 0.7)?)
            }
        })
    }

    pub(crate) fn append(&mut self, input: f64) -> Option<f64> {
        match self {
            Self::Simple(state) => state.append(input),
            Self::Exponential(state) => state.append(input),
            Self::Weighted(state) => state.append(input),
            Self::DoubleExponential(state) => state.append(input),
            Self::TripleExponential(state) => state.append(input),
            Self::Triangular(state) => state.append(input),
            Self::KaufmanAdaptive(state) => state.append(input),
            Self::MesaAdaptive(state) => state.append(input).map(|value| value.mama),
            Self::TillsonTripleExponential(state) => state.append(input),
        }
    }

    /// Whether the wrapped state has produced at least one warmed value.
    #[inline]
    pub(crate) fn is_warm(&self) -> bool {
        self.value().is_some()
    }

    /// The latest average, or `None` during warm-up.
    #[inline]
    pub(crate) fn value(&self) -> Option<f64> {
        match self {
            Self::Simple(state) => state.value(),
            Self::Exponential(state) => state.value(),
            Self::Weighted(state) => state.value(),
            Self::DoubleExponential(state) => state.value(),
            Self::TripleExponential(state) => state.value(),
            Self::Triangular(state) => state.value(),
            Self::KaufmanAdaptive(state) => state.value(),
            Self::MesaAdaptive(state) => state.value().map(|value| value.mama),
            Self::TillsonTripleExponential(state) => state.value(),
        }
    }

    /// Bulk-appends `inputs`, pushing one `f64` per bar (NaN while warming).
    ///
    /// Dispatch happens once for the whole slice instead of once per bar, and
    /// each variant's own bulk kernel runs underneath — those kernels are
    /// contractually bit-identical to their per-bar `append`, so the emitted
    /// series and the exit state match a per-bar drive exactly. MAMA has no
    /// `f64` bulk kernel and keeps the per-bar loop.
    pub(crate) fn extend_slice_into(&mut self, inputs: &[f64], output: &mut Vec<f64>) {
        match self {
            Self::Simple(state) => state.extend_slice_into(inputs, output),
            Self::Exponential(state) => state.extend_slice_into(inputs, output),
            Self::Weighted(state) => state.extend_slice_into(inputs, output),
            Self::DoubleExponential(state) => state.extend_slice_into(inputs, output),
            Self::TripleExponential(state) => state.extend_slice_into(inputs, output),
            Self::Triangular(state) => state.extend_slice_into(inputs, output),
            Self::KaufmanAdaptive(state) => state.extend_slice_into(inputs, output),
            Self::MesaAdaptive(state) => {
                output.reserve(inputs.len());
                output.extend(
                    inputs
                        .iter()
                        .copied()
                        .map(|input| state.append(input).map_or(f64::NAN, |value| value.mama)),
                );
            }
            Self::TillsonTripleExponential(state) => state.extend_slice_into(inputs, output),
        }
    }

    /// Whether this dispatcher wraps a plain EMA state (fused bulk paths).
    #[inline]
    pub(crate) fn is_ema(&self) -> bool {
        matches!(self, Self::Exponential(_))
    }

    /// Mutable access to the wrapped EMA state, if this is the EMA variant.
    #[inline]
    pub(crate) fn as_ema_mut(&mut self) -> Option<&mut ExponentialMovingAverage> {
        match self {
            Self::Exponential(state) => Some(state),
            _ => None,
        }
    }

    /// Whether this dispatcher wraps a plain SMA state (fused bulk paths).
    ///
    /// Note that a `period == 1` dispatcher is an SMA whatever `MaType` it was
    /// built from, which is exactly the state the fused paths can drive.
    #[inline]
    pub(crate) fn is_sma(&self) -> bool {
        matches!(self, Self::Simple(_))
    }

    /// Mutable access to the wrapped SMA state, if this is the SMA variant.
    #[inline]
    pub(crate) fn as_sma_mut(&mut self) -> Option<&mut SimpleMovingAverage> {
        match self {
            Self::Simple(state) => Some(state),
            _ => None,
        }
    }

    /// Restores one SMA leg after a fused bulk loop carried its running sum in
    /// a local: rebuilds the ring from the slice tail and stores the scalar
    /// state, leaving exactly what `period` per-bar appends would have left.
    ///
    /// `inputs` must be at least `period` long and end at the bar the leg was
    /// advanced to.
    #[inline]
    pub(crate) fn restore_sma_leg(state: &mut SimpleMovingAverage, inputs: &[f64], sum: f64) {
        let period = state.period();
        let window = state.window_mut();
        window.clear();
        for &input in &inputs[inputs.len() - period..] {
            window.push(input);
        }
        state.store_bulk_state(sum, Some(sum / period as f64));
    }

    pub(crate) fn reset(&mut self) {
        match self {
            Self::Simple(state) => state.reset(),
            Self::Exponential(state) => state.reset(),
            Self::Weighted(state) => state.reset(),
            Self::DoubleExponential(state) => state.reset(),
            Self::TripleExponential(state) => state.reset(),
            Self::Triangular(state) => state.reset(),
            Self::KaufmanAdaptive(state) => state.reset(),
            Self::MesaAdaptive(state) => state.reset(),
            Self::TillsonTripleExponential(state) => state.reset(),
        }
    }
}
