use super::input_contract::{check_float, check_size, Infinities};
use crate::error::{TaError, TaResult};
use crate::indicators::AverageTrueRange;
use crate::stream::operator_states::*;
use crate::stream::SwingHighLow;
use std::collections::VecDeque;

/// How far a block of [`OrderBlock`] reaches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OrderBlockExtent {
    /// From the last swing against the direction to the new swing: the whole move. Its
    /// volume and the test for a volatile bar are those of the bar that confirms the
    /// swing before the move.
    #[default]
    Leg,
    /// One candle, the one of the last swing against the direction.
    Candle,
}

/// The bar from which a move starts.
#[derive(Debug, Clone, Copy)]
struct Origin {
    high: f64,
    low: f64,
    volume: f64,
    is_volatile: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
/// Persistent Rust state or aligned output type for `OrderBlockValue`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct OrderBlockValue {
    pub ob: f64,
    pub top: f64,
    pub bottom: f64,
    pub ob_volume: f64,
    pub mitigated: f64,
}

/// Causal order-block detection with volatile-bar exclusion and directional
/// mitigation. Dual pivot scales: `swing_length` locates the structure
/// interval, `internal_length` locates the extreme block within it. Bars
/// whose range is at least `threshold * ATR(atr_period)` are excluded from
/// being order blocks. [`OrderBlockExtent`] says what a block is.
#[derive(Debug, Clone)]
/// Persistent Rust state or aligned output type for `OrderBlock`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct OrderBlock {
    atr: AverageTrueRange,
    internal: SwingHighLow,
    structure: SwingHighLow,
    extent: OrderBlockExtent,
    /// The bars from the last one that can be an inner swing on.
    recent: VecDeque<Origin>,
    internal_length: usize,
    internal_low: Option<Origin>,
    internal_high: Option<Origin>,
    structure_low: Option<f64>,
    structure_high: Option<f64>,
    threshold: f64,
    zones: Vec<ObZone>,
    value: Option<OrderBlockValue>,
}

impl OrderBlock {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new(
        swing_length: usize,
        internal_length: usize,
        atr_period: usize,
        threshold: f64,
    ) -> TaResult<Self> {
        validate_period(swing_length)?;
        validate_period(internal_length)?;
        if atr_period == 0 {
            return Err(TaError::InvalidParameter {
                name: "atr_period",
                value: atr_period.to_string(),
                reason: "must be >= 1",
            });
        }
        if threshold < 0.0 {
            return Err(TaError::InvalidParameter {
                name: "threshold",
                value: threshold.to_string(),
                reason: "must be >= 0",
            });
        }
        check_size("swing_length", swing_length)?;
        check_size("internal_length", internal_length)?;
        check_size("atr_period", atr_period)?;
        check_float("threshold", threshold, Infinities::Positive)?;
        Ok(Self {
            atr: AverageTrueRange::new(atr_period)?,
            internal: SwingHighLow::new(internal_length)?,
            structure: SwingHighLow::new(swing_length)?,
            extent: OrderBlockExtent::default(),
            recent: VecDeque::with_capacity(internal_length + 1),
            internal_length,
            internal_low: None,
            internal_high: None,
            structure_low: None,
            structure_high: None,
            threshold,
            zones: Vec::new(),
            value: None,
        })
    }

    /// Selects what a block is, and starts anew.
    #[must_use]
    pub fn with_extent(mut self, extent: OrderBlockExtent) -> Self {
        self.extent = extent;
        self.reset();
        self
    }

    /// The bar from which a move from an inner swing starts, when a bar confirms it.
    fn origin(&self, level: f64, confirmed_by: Origin) -> Option<Origin> {
        match self.extent {
            OrderBlockExtent::Leg => Some(Origin {
                high: level,
                low: level,
                ..confirmed_by
            }),
            OrderBlockExtent::Candle => self.recent.front().copied(),
        }
    }

    /// Computes or updates `append` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn append(&mut self, high: f64, low: f64, close: f64, volume: f64) -> OrderBlockValue {
        let atr = self.atr.append(high, low, close);
        let is_volatile = atr.is_some_and(|atr| high - low >= self.threshold * atr);

        let bar = Origin {
            high,
            low,
            volume,
            is_volatile,
        };
        if self.recent.len() > self.internal_length {
            self.recent.pop_front();
        }
        self.recent.push_back(bar);

        let mut ob = f64::NAN;
        let mut top = f64::NAN;
        let mut bottom = f64::NAN;
        let mut ob_volume = f64::NAN;

        if let Some(internal_swing) = self.internal.append(high, low) {
            match internal_swing.signal {
                signal if signal > 0.0 => {
                    self.internal_high = self.origin(internal_swing.level, bar);
                    let start = self.internal_low.filter(|start| !start.is_volatile);
                    if let (Some(structure_high), Some(start)) = (self.structure_high, start) {
                        if internal_swing.level > structure_high {
                            ob = 1.0;
                            top = match self.extent {
                                OrderBlockExtent::Leg => internal_swing.level,
                                OrderBlockExtent::Candle => start.high,
                            };
                            bottom = start.low;
                            ob_volume = start.volume;
                            self.zones.push(ObZone {
                                direction: ob,
                                top,
                                bottom,
                            });
                            self.structure_high = Some(internal_swing.level);
                        }
                    }
                }
                signal if signal < 0.0 => {
                    self.internal_low = self.origin(internal_swing.level, bar);
                    let start = self.internal_high.filter(|start| !start.is_volatile);
                    if let (Some(structure_low), Some(start)) = (self.structure_low, start) {
                        if internal_swing.level < structure_low {
                            ob = -1.0;
                            top = start.high;
                            bottom = match self.extent {
                                OrderBlockExtent::Leg => internal_swing.level,
                                OrderBlockExtent::Candle => start.low,
                            };
                            ob_volume = start.volume;
                            self.zones.push(ObZone {
                                direction: ob,
                                top,
                                bottom,
                            });
                            self.structure_low = Some(internal_swing.level);
                        }
                    }
                }
                _ => {}
            }
        }

        if let Some(structure_swing) = self.structure.append(high, low) {
            match structure_swing.signal {
                signal if signal > 0.0 => self.structure_high = Some(structure_swing.level),
                signal if signal < 0.0 => self.structure_low = Some(structure_swing.level),
                _ => {}
            }
        }

        let mut mitigated = f64::NAN;
        self.zones.retain(|zone| {
            let filled = (zone.direction > 0.0 && low <= zone.bottom)
                || (zone.direction < 0.0 && high >= zone.top);
            if filled {
                mitigated = zone.direction;
            }
            !filled
        });

        let value = OrderBlockValue {
            ob,
            top,
            bottom,
            ob_volume,
            mitigated,
        };
        self.value = Some(value);
        value
    }

    /// Computes or updates `value` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn value(&self) -> Option<OrderBlockValue> {
        self.value
    }

    /// Reset the persistent state and clear the latest value.
    pub fn reset(&mut self) {
        self.atr.reset();
        self.internal.reset();
        self.structure.reset();
        self.recent.clear();
        self.internal_low = None;
        self.internal_high = None;
        self.structure_low = None;
        self.structure_high = None;
        self.zones.clear();
        self.value = None;
    }
}
