//! Drawn histories of calls, the smallest one that fails, and how many are tried.
//!
//! `LOGIC_CASES` is the number of drawn cases of a rule, `LOGIC_SEED` the seed.

use taflow_metrics::NanPolicy;

use super::subjects::{Before, Class, Input, Members, Row, Series, PIPELINE_METRICS};

const SEED: u64 = 0x5EED_0009;
const USUAL_CASES: u64 = 4_000;

/// SplitMix64: enough to draw cases, and the same on every computer.
pub struct Draw(u64);

impl Draw {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number from `least` to `most`, both included.
    pub fn within(&mut self, least: usize, most: usize) -> usize {
        least + (self.next() % (most - least + 1) as u64) as usize
    }

    pub fn one_in(&mut self, chances: usize) -> bool {
        self.within(1, chances) == 1
    }

    pub fn of<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.within(0, choices.len() - 1)]
    }

    /// A number from `least` to `most`.
    pub fn number(&mut self, least: f64, most: f64) -> f64 {
        least + (most - least) * (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn policy(&mut self) -> NanPolicy {
        self.of(&[NanPolicy::Omit, NanPolicy::Raise])
    }
}

#[derive(Debug, Clone)]
pub enum Call {
    Select(Input, Vec<Row>),
    Append(Row),
    Extend(Vec<Row>),
    /// The second series is one shorter.
    Uneven(Vec<Row>),
    Reset,
}

impl Call {
    /// The input of a call with series.
    pub fn series(&self) -> Series {
        match self {
            Call::Select(_, rows) | Call::Extend(rows) => Series::of(rows),
            Call::Uneven(rows) => {
                let mut series = Series::of(rows);
                series.1.pop();
                series
            }
            Call::Append(_) | Call::Reset => Series::default(),
        }
    }

    fn rows(&mut self) -> Option<&mut Vec<Row>> {
        match self {
            Call::Select(_, rows) | Call::Extend(rows) | Call::Uneven(rows) => Some(rows),
            Call::Append(_) | Call::Reset => None,
        }
    }
}

/// Values that some input refuses, or that are at its edge.
const ODD: [f64; 17] = [
    f64::NAN,
    f64::NAN,
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    -0.0,
    0.0,
    -1.0,
    -1.5,
    -5.0,
    -50.0,
    7.0,
    800.0,
    1.0e308,
    -1.0e308,
    1.0e-300,
    1.0e300,
];

fn draw_value(draw: &mut Draw, input: Input) -> f64 {
    match input {
        Input::Returns | Input::LogReturns => draw.number(-0.1, 0.1),
        Input::Equity => draw.number(80.0, 120.0),
        // Now and then a large part of the capital, which is 100 or 50.
        Input::Pnl(_) if draw.one_in(8) => draw.number(-60.0, 60.0),
        Input::Pnl(_) | Input::RawPnl | Input::Trades => draw.number(-12.0, 12.0),
        Input::Positions | Input::Weights => draw.of(&[-1.0, 0.0, 0.5, 2.0]),
        Input::Contributions | Input::Matrix => draw.number(0.0, 3.0),
    }
}

/// Some rows; now and then an odd value is on one side or on both, anywhere.
fn draw_rows(draw: &mut Draw, input: Input, most: usize) -> Vec<Row> {
    let count = draw.within(0, most);
    let mut rows: Vec<Row> = (0..count)
        .map(|_| [draw_value(draw, input), draw_value(draw, input)])
        .collect();
    let odd = draw.of(&[0, 0, 1, 1, 2]);
    for _ in 0..odd.min(count) {
        let row = &mut rows[draw.within(0, count - 1)];
        let value = draw.of(&ODD);
        match draw.within(0, 2) {
            2 => *row = [value; 2],
            side => row[side] = value,
        }
    }
    rows
}

/// The kinds of input, and now and then a capital that is refused or another.
fn draw_input(draw: &mut Draw, inputs: &[Input]) -> Input {
    match draw.of(inputs) {
        Input::Pnl(capital) if draw.one_in(4) => {
            let mut other = capital;
            other[draw.within(0, 1)] = draw.of(&[0.0, f64::NAN, -1.0, 60.0]);
            Input::Pnl(other)
        }
        input => input,
    }
}

pub fn draw_calls(draw: &mut Draw, inputs: &[Input], paired: bool) -> Vec<Call> {
    // Mostly one domain, so that the calls after the first are of use.
    let usual = draw.of(inputs);
    let count = draw.within(1, 9);
    // Some with more rows than are looked at in one piece.
    let most = draw.of(&[12, 12, 40]);
    (0..count)
        .map(|_| match draw.within(0, 11) {
            0..=3 => {
                let input = if draw.one_in(4) {
                    draw_input(draw, inputs)
                } else {
                    usual
                };
                Call::Select(input, draw_rows(draw, input, most))
            }
            4..=6 => Call::Append(
                *draw_rows(draw, usual, 2)
                    .first()
                    .unwrap_or(&[f64::NAN, 1.0]),
            ),
            7 if paired => Call::Uneven(draw_rows(draw, usual, most)),
            8 => Call::Reset,
            _ => Call::Extend(draw_rows(draw, usual, most)),
        })
        .collect()
}

/// A few metrics with their own policies; one may be fed before it is added.
pub fn draw_members(draw: &mut Draw, inputs: &[Input]) -> Members {
    (0..draw.within(1, 5))
        .map(|_| {
            let place = if draw.one_in(4) {
                PIPELINE_METRICS + draw.within(0, 1)
            } else {
                draw.within(0, PIPELINE_METRICS - 1)
            };
            let before: Before = draw.one_in(3).then(|| {
                let input = draw.of(inputs);
                (input, Series::of(&draw_rows(draw, input, 6)))
            });
            (place, draw.policy(), before)
        })
        .collect()
}

/// A class with a policy and a history of calls.
#[derive(Clone)]
pub struct Case {
    pub class: Class,
    pub policy: NanPolicy,
    pub calls: Vec<Call>,
}

pub fn draw_case(draw: &mut Draw, class: Class) -> Case {
    Case {
        class,
        policy: draw.policy(),
        calls: draw_calls(draw, class.inputs, class.paired),
    }
}

/// Histories with one call less, or a call with one row less.
pub fn simpler(calls: &[Call]) -> Vec<Vec<Call>> {
    let mut found = Vec::new();
    for place in 0..calls.len() {
        let mut less = calls.to_vec();
        less.remove(place);
        found.push(less);
        let rows = calls[place].clone().rows().map_or(0, |rows| rows.len());
        for row in 0..rows {
            let mut less = calls.to_vec();
            less[place].rows().expect("it has rows").remove(row);
            found.push(less);
        }
    }
    found
}

fn setting(name: &str, usual: u64) -> u64 {
    std::env::var(name).map_or(usual, |text| {
        text.parse()
            .unwrap_or_else(|_| panic!("{name} is not a whole number: {text}"))
    })
}

/// Tries drawn cases. The first that fails is made simpler while it still does.
pub fn every<C>(
    id: &str,
    make: impl Fn(&mut Draw, usize) -> C,
    simpler: impl Fn(&C) -> Vec<C>,
    show: impl Fn(&C) -> String,
    check: impl Fn(&C) -> Result<(), String>,
) {
    let seed = setting("LOGIC_SEED", SEED);
    for number in 0..setting("LOGIC_CASES", USUAL_CASES) {
        let mut draw = Draw::new(seed ^ number.wrapping_mul(0xA24B_AED4_963E_E407));
        let mut case = make(&mut draw, number as usize);
        let Err(mut why) = check(&case) else { continue };
        while let Some((less, reason)) = simpler(&case)
            .into_iter()
            .find_map(|less| check(&less).err().map(|reason| (less, reason)))
        {
            (case, why) = (less, reason);
        }
        panic!(
            "{id}: {}: {why} (case {number}, LOGIC_SEED={seed})",
            show(&case)
        );
    }
}
