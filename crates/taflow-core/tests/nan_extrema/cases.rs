//! Drawn cases, the smallest one that fails, and how many are tried.
//!
//! `LOGIC_CASES` is the number of drawn cases of a rule, `LOGIC_SEED` the seed.

use std::fmt;

use super::subjects::{Class, Parameters, CLASSES};

const SEED: u64 = 0x5EED_0012;

/// SplitMix64: enough to draw cases, and the same on every computer.
pub struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number from `least` to `most`, both included.
    fn within(&mut self, least: usize, most: usize) -> usize {
        least + (self.next() % (most - least + 1) as u64) as usize
    }

    fn one_in(&mut self, chances: usize) -> bool {
        self.within(1, chances) == 1
    }

    fn of<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.within(0, choices.len() - 1)]
    }
}

/// A class with its parameters, its bars, and the lengths of the chunks.
#[derive(Clone)]
pub struct Case {
    pub class: Class,
    pub parameters: Parameters,
    pub high: Vec<f64>,
    pub low: Vec<f64>,
    pub close: Vec<f64>,
    /// What is left after the last one is one more chunk.
    pub chunks: Vec<usize>,
}

impl Case {
    pub fn bars(&self) -> [&[f64]; 3] {
        [&self.high, &self.low, &self.close]
    }

    pub fn part(&self, start: usize, end: usize) -> [&[f64]; 3] {
        self.bars().map(|series| &series[start..end])
    }

    pub fn len(&self) -> usize {
        self.close.len()
    }

    /// Start and end of each chunk; a chunk may be empty.
    pub fn splits(&self) -> Vec<(usize, usize)> {
        let mut start = 0;
        let mut splits = Vec::new();
        for length in self.chunks.iter().copied().chain([usize::MAX]) {
            let end = start + length.min(self.len() - start);
            splits.push((start, end));
            start = end;
        }
        splits
    }
}

impl fmt::Debug for Case {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Parameters {
            period,
            averages,
            rsi,
        } = self.parameters;
        write!(f, "{:?}({period}", self.class)?;
        if self.class.averages() > 0 {
            write!(
                f,
                ", (type, period) {:?}",
                &averages[..self.class.averages()]
            )?;
        }
        if self.class == Class::StochasticRelativeStrengthIndex {
            write!(f, ", RSI {rsi}")?;
        }
        write!(
            f,
            "), high {:?}, low {:?}, close {:?}, chunks {:?} and the rest",
            self.high, self.low, self.close, self.chunks
        )
    }
}

/// Values with many ties, both zeros, and now and then an infinity.
fn draw_values(draw: &mut Draw, bars: usize) -> Vec<f64> {
    let few = [0.0, -0.0, 1.0, 1.0, 2.0, -1.0];
    let kind = draw.within(0, 3);
    let infinite = draw.one_in(4);
    (0..bars)
        .map(|_| {
            if infinite && draw.one_in(12) {
                return draw.of(&[f64::INFINITY, f64::NEG_INFINITY]);
            }
            match kind {
                0 => draw.of(&few),
                1 => 7.0,
                2 => draw.within(1, 9) as f64,
                _ => draw.within(0, 100_000) as f64 / 101.0,
            }
        })
        .collect()
}

/// Puts NaN on some bars: none, any, the ends, a run, or one after the other.
fn draw_nans(draw: &mut Draw, series: &mut [f64], width: usize) {
    if series.is_empty() {
        return;
    }
    let last = series.len() - 1;
    match draw.within(0, 6) {
        0 => {}
        1 => series[draw.within(0, last)] = f64::NAN,
        2 => series[0] = f64::NAN,
        3 => series[last] = f64::NAN,
        4 => {
            let start = draw.within(0, last);
            let end = last.min(start + draw.within(0, width));
            series[start..=end].fill(f64::NAN);
        }
        // The next one comes on the bar on which the last one leaves, or beside it.
        5 => {
            let step = (width + draw.within(0, 2)).saturating_sub(1).max(1);
            let start = draw.within(0, last);
            series
                .iter_mut()
                .skip(start)
                .step_by(step)
                .for_each(|value| *value = f64::NAN);
        }
        _ => {
            for value in series.iter_mut() {
                if draw.one_in(8) {
                    *value = f64::NAN;
                }
            }
        }
    }
}

fn draw_case(draw: &mut Draw, class: Class) -> Case {
    let averages = [(); 2].map(|()| (draw.within(0, 8) as i32, draw.within(1, 4)));
    // MAMA warms up for 32 bars.
    let slow = averages[..class.averages()]
        .iter()
        .any(|&(kind, _)| kind == 7);
    let bars = draw.within(0, if slow { 90 } else { 30 });
    let most = if draw.one_in(6) { bars.max(1) + 3 } else { 6 };
    let parameters = Parameters {
        period: draw.within(class.least_period(), most),
        averages,
        rsi: draw.within(2, 4),
    };
    let close = draw_values(draw, bars);
    let (mut high, mut low) = if draw.one_in(3) {
        (draw_values(draw, bars), draw_values(draw, bars))
    } else {
        (close.clone(), close.clone())
    };
    if draw.one_in(2) {
        high.iter_mut().for_each(|value| *value += 0.5);
        low.iter_mut().for_each(|value| *value -= 0.5);
    }
    let mut case = Case {
        class,
        parameters,
        high,
        low,
        close,
        chunks: (0..draw.within(0, 6)).map(|_| draw.within(0, 12)).collect(),
    };
    let width = parameters.period;
    if draw.one_in(3) {
        // A bar that is missing on every input.
        draw_nans(draw, &mut case.close, width);
        for bar in 0..bars {
            if case.close[bar].is_nan() {
                case.high[bar] = f64::NAN;
                case.low[bar] = f64::NAN;
            }
        }
    } else {
        draw_nans(draw, &mut case.high, width);
        draw_nans(draw, &mut case.low, width);
        if draw.one_in(2) || class.least_period() == 1 && class.averages() == 0 {
            draw_nans(draw, &mut case.close, width);
        }
    }
    case
}

/// Cases with one thing less: a bar, a chunk, a step of a parameter, a value.
fn smaller(case: &Case) -> Vec<Case> {
    let mut found = Vec::new();
    let mut size = case.len() / 2;
    while size > 0 {
        for start in (0..case.len()).step_by(size) {
            let end = (start + size).min(case.len());
            let mut less = case.clone();
            less.high.drain(start..end);
            less.low.drain(start..end);
            less.close.drain(start..end);
            found.push(less);
        }
        size /= 2;
    }
    if case.len() == 1 {
        let mut less = case.clone();
        (less.high, less.low, less.close) = Default::default();
        found.push(less);
    }
    for place in 0..case.chunks.len() {
        let mut less = case.clone();
        less.chunks.remove(place);
        found.push(less);
    }
    if case.parameters.period > case.class.least_period() {
        let mut less = case.clone();
        less.parameters.period -= 1;
        found.push(less);
    }
    for place in 0..case.class.averages() {
        let (kind, period) = case.parameters.averages[place];
        for average in [(0, period), (kind, period - 1)] {
            if average != (kind, period) && average.1 > 0 {
                let mut less = case.clone();
                less.parameters.averages[place] = average;
                found.push(less);
            }
        }
    }
    for bar in 0..case.len() {
        for series in 0..3 {
            for value in [1.0, 2.0] {
                let mut less = case.clone();
                let values = [&mut less.high, &mut less.low, &mut less.close];
                let old = &mut *values.into_iter().nth(series).unwrap();
                // 1 is smaller than 2, and 2 than anything else.
                if old[bar] != 1.0 && old[bar] != value {
                    old[bar] = value;
                    found.push(less);
                }
            }
        }
    }
    found
}

/// Tries the fixed cases, then drawn ones, and reports the smallest that fails.
///
/// `keeps` says what is wrong with a case. Each case runs on one class; `classes`
/// take turns.
pub fn rule(
    id: &str,
    classes: &[Class],
    fixed: &[Case],
    keeps: impl Fn(&Case) -> Result<(), String>,
) {
    let read = |name: &str, usual: u64| {
        std::env::var(name).map_or(usual, |text| text.parse().expect("a whole number"))
    };
    let (count, seed) = (read("LOGIC_CASES", 6_000), read("LOGIC_SEED", SEED));
    let fail =
        |case: &Case, why: &str, from: &str| -> ! { panic!("{id}: {why}; {case:?}; {from}") };
    for case in fixed {
        if let Err(why) = keeps(case) {
            fail(case, &why, "a fixed case");
        }
    }
    for number in 0..count {
        let mut draw = Draw(seed ^ number.wrapping_mul(0xD134_2543_DE82_EF95));
        let mut case = draw_case(&mut draw, classes[number as usize % classes.len()]);
        let Err(mut why) = keeps(&case) else {
            continue;
        };
        while let Some((less, reason)) = smaller(&case)
            .into_iter()
            .find_map(|less| keeps(&less).err().map(|reason| (less, reason)))
        {
            (case, why) = (less, reason);
        }
        fail(
            &case,
            &why,
            &format!("smallest of case {number}, seed {seed}"),
        );
    }
}

/// The classes with a moving average around the extremum.
pub fn averaged() -> Vec<Class> {
    CLASSES
        .into_iter()
        .filter(|class| class.averages() > 0)
        .collect()
}
