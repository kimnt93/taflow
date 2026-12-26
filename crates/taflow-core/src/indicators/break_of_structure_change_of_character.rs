use super::input_contract::check_size;
use crate::error::TaResult;
use crate::stream::*;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq)]
/// Persistent Rust state or aligned output type for `BreakOfStructureChangeOfCharacterValue`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct BreakOfStructureChangeOfCharacterValue {
    pub bos: f64,
    pub choch: f64,
    pub level: f64,
    pub broken: f64,
}

/// The bars from which [`BreakOfStructureChangeOfCharacter`] takes the four points
/// of a structure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StructureFrom {
    /// The last four bars, each of which must be a swing. With a length above 1 two
    /// lows, or two highs, that are two bars apart are both swings only when they
    /// are equal, so there is never an event.
    #[default]
    Bars,
    /// The last four swings that alternate, with any number of bars between them. In a
    /// run of highs, or of lows, the strongest is the point, the first one of equals.
    /// A bar that is both a high and a low is no swing.
    Swings,
}

/// Causal break-of-structure and change-of-character events.
#[derive(Debug, Clone)]
/// Persistent Rust state or aligned output type for `BreakOfStructureChangeOfCharacter`.
///
/// The state consumes chronological inputs causally, preserves warm-up
/// values, and exposes the current result through its public API.
pub struct BreakOfStructureChangeOfCharacter {
    structure_from: StructureFrom,
    swing: SwingHighLow,
    swings: VecDeque<(f64, f64)>,
    /// The four points are a structure that already had its event.
    is_reported: bool,
    pending: Option<(f64, f64)>,
    trend: Option<f64>,
    value: Option<BreakOfStructureChangeOfCharacterValue>,
}

impl BreakOfStructureChangeOfCharacter {
    /// Computes or updates `new` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn new(swing_length: usize) -> TaResult<Self> {
        check_size("swing_length", swing_length)?;
        Ok(Self {
            structure_from: StructureFrom::default(),
            swing: SwingHighLow::new(swing_length)?,
            swings: VecDeque::with_capacity(4),
            is_reported: false,
            pending: None,
            trend: None,
            value: None,
        })
    }

    /// Selects the points of a structure, and starts anew.
    #[must_use]
    pub fn with_structure_from(mut self, structure_from: StructureFrom) -> Self {
        self.structure_from = structure_from;
        self.reset();
        self
    }

    /// Adds a swing to the four points, and tells whether they are others than before
    /// and can be a structure without an event so far.
    #[inline]
    fn add_point(&mut self, signal: f64, level: f64) -> bool {
        if self.structure_from == StructureFrom::Swings {
            if signal.is_nan() {
                return false;
            }
            if let Some(last) = self.swings.back_mut().filter(|last| last.0 == signal) {
                let is_stronger = if signal > 0.0 {
                    level > last.1
                } else {
                    level < last.1
                };
                if is_stronger {
                    last.1 = level;
                }
                return is_stronger && !self.is_reported;
            }
        }
        self.swings.push_back((signal, level));
        if self.swings.len() > 4 {
            self.swings.pop_front();
        }
        self.is_reported = false;
        true
    }

    /// Computes or updates `append` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn append(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
    ) -> BreakOfStructureChangeOfCharacterValue {
        let mut bos = f64::NAN;
        let mut choch = f64::NAN;
        let mut level = f64::NAN;
        let mut broken = f64::NAN;

        if let Some((direction, pending_level)) = self.pending {
            let crossed = (direction > 0.0 && close > pending_level)
                || (direction < 0.0 && close < pending_level);
            if crossed {
                broken = direction;
                level = pending_level;
                self.pending = None;
                self.trend = Some(direction);
            }
        }

        if let Some(swing) = self.swing.append(high, low) {
            if self.add_point(swing.signal, swing.level) && self.swings.len() == 4 {
                // Stack copy instead of a per-event heap allocation.
                let items = [
                    self.swings[0],
                    self.swings[1],
                    self.swings[2],
                    self.swings[3],
                ];
                let bullish = items[0].0 < 0.0
                    && items[1].0 > 0.0
                    && items[2].0 < 0.0
                    && items[3].0 > 0.0
                    && items[0].1 < items[2].1
                    && items[1].1 < items[3].1;
                let bearish = items[0].0 > 0.0
                    && items[1].0 < 0.0
                    && items[2].0 > 0.0
                    && items[3].0 < 0.0
                    && items[0].1 > items[2].1
                    && items[1].1 > items[3].1;
                let direction = if bullish {
                    Some(1.0)
                } else if bearish {
                    Some(-1.0)
                } else {
                    None
                };
                if let Some(direction) = direction {
                    bos = direction;
                    choch = if self.trend.is_some_and(|trend| trend != direction) {
                        direction
                    } else {
                        f64::NAN
                    };
                    level = items[1].1;
                    self.pending = Some((direction, level));
                    self.is_reported = true;
                }
            }
        }

        let value = BreakOfStructureChangeOfCharacterValue {
            bos,
            choch,
            level,
            broken,
        };
        self.value = Some(value);
        value
    }

    /// Computes or updates `value` through the native Rust kernel.
    ///
    /// Parameters are the typed series and configuration values in the signature.
    ///
    /// Returns the computed value, aligned history, or a validation error.
    pub fn value(&self) -> Option<BreakOfStructureChangeOfCharacterValue> {
        self.value
    }

    /// Reset the persistent state and clear the latest value.
    pub fn reset(&mut self) {
        self.swing.reset();
        self.swings.clear();
        self.is_reported = false;
        self.pending = None;
        self.trend = None;
        self.value = None;
    }
}
