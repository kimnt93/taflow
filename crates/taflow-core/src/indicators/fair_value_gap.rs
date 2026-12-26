use super::input_contract::check_size;
use crate::error::TaResult;

#[derive(Debug, Clone, Copy)]
struct FvgZone {
    direction: f64,
    top: f64,
    bottom: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FairValueGapValue {
    pub signal: f64,
    pub top: f64,
    pub bottom: f64,
    pub mitigated: f64,
}

#[derive(Debug, Clone, Default)]
/// Causal fair-value-gap detection with directional mitigation events.
///
/// A gap lies between the bar two back and the current one, so the first signal
/// can come on the third bar.
pub struct FairValueGap {
    /// Open, high, low and close of the last bar, and of the one before it.
    last: Option<(f64, f64, f64, f64)>,
    two_back: Option<(f64, f64, f64, f64)>,
    zones: Vec<FvgZone>,
    max_zones: Option<usize>,
    value: Option<FairValueGapValue>,
}

impl FairValueGap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps at most `max_zones` open gaps: a new one takes the place of the
    /// oldest, which then has no mitigation event.
    ///
    /// Without a limit a gap that is never filled stays for good, and each bar
    /// looks at all of them.
    pub fn with_max_zones(max_zones: usize) -> TaResult<Self> {
        if max_zones == 0 {
            return Err(crate::indicators::invalid_period("max_zones", max_zones, 1));
        }
        check_size("max_zones", max_zones)?;
        Ok(Self {
            max_zones: Some(max_zones),
            ..Self::default()
        })
    }

    pub fn append(
        &mut self,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
    ) -> Option<FairValueGapValue> {
        let mut mitigated = f64::NAN;
        self.zones.retain(|zone| {
            let filled = (zone.direction > 0.0 && low <= zone.top)
                || (zone.direction < 0.0 && high >= zone.bottom);
            if filled {
                mitigated = zone.direction;
            }
            !filled
        });
        let mut signal = f64::NAN;
        let mut top = f64::NAN;
        let mut bottom = f64::NAN;
        if let (Some((_, old_high, old_low, _)), Some((middle_open, _, _, middle_close))) =
            (self.two_back, self.last)
        {
            if old_high < low && middle_close > middle_open {
                signal = 1.0;
                top = low;
                bottom = old_high;
                self.zones.push(FvgZone {
                    direction: signal,
                    top,
                    bottom,
                });
            } else if old_low > high && middle_close < middle_open {
                signal = -1.0;
                top = old_low;
                bottom = high;
                self.zones.push(FvgZone {
                    direction: signal,
                    top,
                    bottom,
                });
            }
        }
        if self.max_zones.is_some_and(|most| self.zones.len() > most) {
            self.zones.remove(0);
        }
        self.two_back = self.last.replace((open, high, low, close));
        let value = FairValueGapValue {
            signal,
            top,
            bottom,
            mitigated,
        };
        self.value = Some(value);
        Some(value)
    }

    pub fn value(&self) -> Option<FairValueGapValue> {
        self.value
    }

    pub fn reset(&mut self) {
        self.last = None;
        self.two_back = None;
        self.zones.clear();
        self.value = None;
    }
}
