//! Persistent session volume profile levels.

use super::input_contract::{check_float, check_lengths, check_size, Infinities};
use crate::error::{TaError, TaResult};

/// Point of control and value-area bounds for one session bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionVolumeLevelsValue {
    pub point_of_control: f64,
    pub value_area_high: f64,
    pub value_area_low: f64,
}

/// A fixed number of bins from the session low up, as wide as the first bar
/// makes them.
///
/// A new low moves all of them, with the volume that they hold.
#[derive(Debug, Clone)]
struct RangeBins {
    bins: usize,
    low: Option<f64>,
    high: f64,
    step: f64,
    histogram: Vec<f64>,
}

impl RangeBins {
    fn new(bins: usize) -> Self {
        Self {
            bins,
            low: None,
            high: 0.0,
            step: 1.0,
            histogram: vec![0.0; bins],
        }
    }

    #[inline]
    fn append(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
        anchor: bool,
        value_area: f64,
    ) -> SessionVolumeLevelsValue {
        if anchor || self.low.is_none() {
            self.low = Some(low);
            self.high = high;
            self.step = ((high - low) / self.bins as f64).max(1.0e-12);
            self.histogram.fill(0.0);
        }
        let session_low = self.low.as_mut().expect("initialized above");
        *session_low = session_low.min(low);
        self.high = self.high.max(high);
        let low_value = *session_low;
        let index =
            (((close - low_value) / self.step) as isize).clamp(0, self.bins as isize - 1) as usize;
        self.histogram[index] += volume;
        let mut poc = 0usize;
        let mut total = 0.0;
        for (bin, &value) in self.histogram.iter().enumerate() {
            if self.histogram[poc] < value {
                poc = bin;
            }
            total += value;
        }
        let target = total * value_area;
        let (mut left, mut right, mut accumulated) = (poc, poc, self.histogram[poc]);
        while accumulated < target && (left > 0 || right + 1 < self.bins) {
            if left == 0 {
                right += 1;
            } else if right + 1 == self.bins
                || self.histogram[left - 1] >= self.histogram[right + 1]
            {
                left -= 1;
            } else {
                right += 1;
            }
            accumulated = self.histogram[left..=right].iter().sum();
        }
        SessionVolumeLevelsValue {
            point_of_control: (poc as f64 + 0.5) * self.step + low_value,
            value_area_high: (right as f64 + 0.5) * self.step + low_value,
            value_area_low: (left as f64 + 0.5) * self.step + low_value,
        }
    }

    fn reset(&mut self) {
        self.low = None;
        self.high = 0.0;
        self.step = 1.0;
        self.histogram.fill(0.0);
    }
}

/// Bins that stay where they are: bin `k` holds the prices from `k * bin_size` up
/// to, but not including, `(k + 1) * bin_size`.
///
/// Only bins with volume are stored, so that the memory follows the bars of the
/// session and not its price range.
#[derive(Debug, Clone)]
struct PriceBins {
    bin_size: f64,
    /// Each bin with its volume, in the order of the prices.
    occupied: Vec<(i64, f64)>,
    /// The place in `occupied` of the bin with the most volume, the lowest on a tie.
    fullest: usize,
    total: f64,
}

/// The bins on both sides of 0 that f64 tells apart: 2^53.
const LAST_BIN: f64 = 9_007_199_254_740_992.0;

impl PriceBins {
    fn new(bin_size: f64) -> TaResult<Self> {
        check_float("bin_size", bin_size, Infinities::Refused)?;
        if bin_size <= 0.0 {
            return Err(TaError::InvalidParameter {
                name: "bin_size",
                value: bin_size.to_string(),
                reason: "must be > 0",
            });
        }
        Ok(Self {
            bin_size,
            occupied: Vec::new(),
            fullest: 0,
            total: 0.0,
        })
    }

    /// The bin of a price, or `None` where there is none that f64 can name.
    ///
    /// The price, the size of a bin and their quotient are each right to half of
    /// their last place, 1.5 epsilon together. Within 2 epsilon of a whole number
    /// the price is on the lower edge of that bin: 100.3 is in bin 1003 of 0.1,
    /// although its quotient in f64 is 1002.9999999999999.
    fn bin_of(&self, price: f64) -> Option<i64> {
        let place = price / self.bin_size;
        let edge = place.round();
        let bin = if (place - edge).abs() <= 2.0 * f64::EPSILON * place.abs() {
            edge
        } else {
            place.floor()
        };
        (bin.abs() < LAST_BIN).then_some(bin as i64)
    }

    /// Books volume at a price. A volume that is not a finite number above 0, or
    /// a price without a bin, books nothing.
    fn book(&mut self, price: f64, volume: f64) {
        if !(volume > 0.0 && volume.is_finite()) {
            return;
        }
        let Some(bin) = self.bin_of(price) else {
            return;
        };
        let place = match self.occupied.binary_search_by_key(&bin, |&(bin, _)| bin) {
            Ok(place) => place,
            Err(place) => {
                if place <= self.fullest && !self.occupied.is_empty() {
                    self.fullest += 1;
                }
                self.occupied.insert(place, (bin, 0.0));
                place
            }
        };
        self.occupied[place].1 += volume;
        self.total += volume;
        let (most, booked) = (self.occupied[self.fullest].1, self.occupied[place].1);
        if booked > most || (booked == most && place < self.fullest) {
            self.fullest = place;
        }
    }

    fn center(&self, place: usize) -> f64 {
        (self.occupied[place].0 as f64 + 0.5) * self.bin_size
    }

    /// The levels of the volume so far; NaN before the first volume.
    ///
    /// The value area grows from the fullest bin by one bin at a time, to the side
    /// with more volume, down on a tie, until it holds its share. A bin without
    /// volume loses against one with volume and wins a tie below, so between two
    /// stored bins the way is known, and is taken in one step.
    fn levels(&self, value_area: f64) -> SessionVolumeLevelsValue {
        let Some(&(_, most)) = self.occupied.get(self.fullest) else {
            return SessionVolumeLevelsValue {
                point_of_control: f64::NAN,
                value_area_high: f64::NAN,
                value_area_low: f64::NAN,
            };
        };
        let target = self.total * value_area;
        let last = self.occupied.len() - 1;
        let (mut left, mut right, mut accumulated) = (self.fullest, self.fullest, most);
        while accumulated < target && (left > 0 || right < last) {
            let goes_up = if left == 0 {
                true
            } else if right == last {
                false
            } else {
                let (below, above) = (self.occupied[left - 1], self.occupied[right + 1]);
                let is_next_above = above.0 == self.occupied[right].0 + 1;
                let is_next_below = below.0 == self.occupied[left].0 - 1;
                is_next_above && !(is_next_below && below.1 >= above.1)
            };
            let place = if goes_up {
                right += 1;
                right
            } else {
                left -= 1;
                left
            };
            accumulated += self.occupied[place].1;
        }
        SessionVolumeLevelsValue {
            point_of_control: self.center(self.fullest),
            value_area_high: self.center(right),
            value_area_low: self.center(left),
        }
    }

    fn reset(&mut self) {
        self.occupied.clear();
        self.fullest = 0;
        self.total = 0.0;
    }
}

#[derive(Debug, Clone)]
enum Profile {
    Range(RangeBins),
    Price(PriceBins),
}

/// Session volume profile state.
#[derive(Debug, Clone)]
pub struct SessionVolumeLevels {
    profile: Profile,
    value_area: f64,
    value: Option<SessionVolumeLevelsValue>,
}

fn check_value_area(value_area: f64) -> TaResult<()> {
    if !(0.0..=1.0).contains(&value_area) || value_area == 0.0 {
        return Err(TaError::InvalidParameter {
            name: "value_area",
            value: value_area.to_string(),
            reason: "must be in (0, 1]",
        });
    }
    Ok(())
}

impl SessionVolumeLevels {
    /// Divides the range of the first bar of each session into `bins`.
    pub fn new(bins: usize, value_area: f64) -> TaResult<Self> {
        if bins < 1 {
            return Err(crate::indicators::invalid_period("bins", bins, 1));
        }
        check_value_area(value_area)?;
        check_size("bins", bins)?;
        Ok(Self {
            profile: Profile::Range(RangeBins::new(bins)),
            value_area,
            value: None,
        })
    }

    /// Books volume in bins of a fixed place: bin `k` holds the prices from
    /// `k * bin_size` up to, but not including, `(k + 1) * bin_size`.
    ///
    /// The volume of a bar is booked at its close. A close that is within the
    /// rounding of f64 of an edge is on that edge. The levels are the centres of
    /// their bins, and NaN before the first volume of a session. A bar books
    /// nothing when its volume is not a finite number above 0, or its close is
    /// not finite or 2^53 bins or more away from 0. `high` and `low` are not used.
    pub fn with_bin_size(bin_size: f64, value_area: f64) -> TaResult<Self> {
        check_value_area(value_area)?;
        Ok(Self {
            profile: Profile::Price(PriceBins::new(bin_size)?),
            value_area,
            value: None,
        })
    }

    pub fn append(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
        anchor: bool,
    ) -> SessionVolumeLevelsValue {
        let value = match &mut self.profile {
            Profile::Range(bins) => bins.append(high, low, close, volume, anchor, self.value_area),
            Profile::Price(bins) => {
                if anchor {
                    bins.reset();
                }
                bins.book(close, volume);
                bins.levels(self.value_area)
            }
        };
        self.value = Some(value);
        value
    }

    #[allow(clippy::too_many_arguments, reason = "the argument list is public API")]
    pub fn extend_slice_into(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        volume: &[f64],
        anchor: &[bool],
        point_of_control: &mut Vec<f64>,
        value_area_high: &mut Vec<f64>,
        value_area_low: &mut Vec<f64>,
    ) -> TaResult<()> {
        check_lengths(
            high.len(),
            [low.len(), close.len(), volume.len(), anchor.len()],
        )?;
        for ((((&high, &low), &close), &volume), &anchor) in
            high.iter().zip(low).zip(close).zip(volume).zip(anchor)
        {
            let value = self.append(high, low, close, volume, anchor);
            point_of_control.push(value.point_of_control);
            value_area_high.push(value.value_area_high);
            value_area_low.push(value.value_area_low);
        }
        Ok(())
    }

    pub fn value(&self) -> Option<SessionVolumeLevelsValue> {
        self.value
    }

    pub fn reset(&mut self) {
        match &mut self.profile {
            Profile::Range(bins) => bins.reset(),
            Profile::Price(bins) => bins.reset(),
        }
        self.value = None;
    }
}
