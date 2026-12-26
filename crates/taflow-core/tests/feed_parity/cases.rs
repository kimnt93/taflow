//! Drawn cases, the smallest one that fails, and how many are tried.
//!
//! `LOGIC_CASES` is the number of drawn cases of a rule, `LOGIC_SEED` the seed.

use std::fmt;

use super::subjects::{Bar, Class, Kind, Series, Subject};

const SEED: u64 = 0x5EED_0014;
/// About a hundred for each class.
const USUAL_CASES: u64 = 8_500;

/// Bars that decide the edge of each pattern that a random walk hardly makes:
/// open, high, low and close in cents from the close before the pattern.
const SHAPES: [&[[i32; 4]]; 22] = [
    &[
        [0, 0, -310, -300],
        [-400, -380, -420, -400],
        [-330, -40, -340, -50],
    ],
    &[
        [0, 10, -310, -300],
        [-360, -350, -440, -420],
        [-430, -400, -500, -480],
        [-490, -470, -570, -550],
        [-540, -320, -550, -330],
    ],
    &[
        [0, 0, -100, -100],
        [-100, -100, -200, -200],
        [-230, -190, -290, -280],
        [-180, -180, -300, -300],
    ],
    &[[0, 10, -310, -300], [-600, -290, -610, -300]],
    &[[0, 10, -310, -300], [-400, -290, -410, -298]],
    &[[0, 0, -250, -250], [60, 350, 60, 350]],
    &[
        [0, 10, -210, -200],
        [-100, -90, -310, -300],
        [-200, -190, -410, -400],
        [-350, -280, -460, -450],
        [-320, -90, -330, -100],
    ],
    &[
        [0, 410, -10, 400],
        [460, 470, 420, 430],
        [420, 430, 370, 380],
        [400, 410, 350, 360],
        [380, 610, 370, 600],
    ],
    &[[0, 10, -310, -300], [-400, -300, -410, -310]],
    &[[0, 10, -310, -300], [-400, -90, -410, -100]],
    &[
        [0, 420, -10, 400],
        [360, 370, 310, 320],
        [320, 330, 270, 280],
        [280, 290, 230, 240],
        [260, 610, 250, 600],
    ],
    &[
        [0, 10, -310, -300],
        [-280, -90, -285, -100],
        [-50, -40, -310, -300],
    ],
    &[
        [0, 110, -10, 100],
        [50, 210, 40, 200],
        [150, 310, 140, 300],
        [350, 360, -60, -50],
    ],
    &[
        [0, 0, -650, -300],
        [-100, -90, -700, -250],
        [-250, -250, -280, -280],
    ],
    &[
        [0, 0, -650, -300],
        [-100, -90, -600, -250],
        [-250, -250, -280, -280],
    ],
    &[[0, 10, -310, -300], [-400, -190, -410, -200]],
    &[
        [0, 310, -10, 300],
        [400, 410, 350, 360],
        [390, 400, 140, 150],
    ],
    &[
        [0, 10, -310, -300],
        [-100, -90, -400, -200],
        [-300, -240, -310, -250],
    ],
    &[
        [0, 310, -10, 300],
        [400, 610, 390, 600],
        [500, 510, 90, 150],
    ],
    &[
        [0, 310, -10, 300],
        [400, 410, 350, 360],
        [440, 450, 320, 330],
    ],
    // A hammer below the last close.
    &[[0, 10, -310, -300], [-320, -318, -400, -310]],
    // Rickshaw men with a body near a tenth of the usual range.
    &[[0, 160, -150, 5], [5, 120, -100, 11], [11, 130, -110, 3]],
];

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

/// Some bars, in one slice or one after the other.
#[derive(Debug, Clone, Copy)]
pub enum Step {
    Chunk(usize),
    Ticks(usize),
}

impl Step {
    fn bars(self) -> usize {
        match self {
            Step::Chunk(bars) | Step::Ticks(bars) => bars,
        }
    }
}

/// A class with its parameters, its bars, and a way to feed them.
#[derive(Clone)]
pub struct Case {
    pub class: Class,
    pub periods: [usize; 3],
    pub bars: Vec<Bar>,
    /// What is left after the last one is one more chunk.
    pub steps: Vec<Step>,
}

impl Case {
    pub fn new_state(&self) -> Box<dyn Subject> {
        (self.class.make)(self.periods)
    }

    /// The bars by series.
    pub fn columns(&self) -> [Vec<f64>; 4] {
        [0, 1, 2, 3].map(|place| self.bars.iter().map(|bar| bar[place]).collect())
    }

    /// Each step with its first bar, and the bar after its last one.
    pub fn parts(&self) -> Vec<(Step, usize, usize)> {
        let (mut start, mut parts) = (0, Vec::new());
        for step in self.steps.iter().copied().chain([Step::Chunk(usize::MAX)]) {
            let end = start + step.bars().min(self.bars.len() - start);
            parts.push((step, start, end));
            start = end;
        }
        parts
    }
}

/// The bars from `start` to `end` of each series.
pub fn part(columns: &[Vec<f64>; 4], start: usize, end: usize) -> Series<'_> {
    [0, 1, 2, 3].map(|place| &columns[place][start..end])
}

impl fmt::Debug for Case {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{:?}, {} bars {:?}, fed as {:?} and the rest",
            self.class.name,
            self.periods,
            self.bars.len(),
            self.bars,
            self.steps
        )
    }
}

/// Candles near each other in whole cents, so that patterns and ties are common.
fn draw_candles(draw: &mut Draw, bars: usize) -> Vec<Bar> {
    let mut candles: Vec<[i32; 4]> = vec![[10_000, 10_005, 9_995, 10_002]];
    let mut turn = draw.within(0, 2 * SHAPES.len() - 1);
    while candles.len() < bars {
        let [open, high, low, close] = candles[candles.len() - 1];
        if candles.len().is_multiple_of(9) {
            let sign = if turn.is_multiple_of(2) { 1 } else { -1 };
            for shape in SHAPES[turn / 2 % SHAPES.len()] {
                let [o, h, l, c] = shape.map(|offset| close + sign * offset);
                candles.push([o, h.max(l), h.min(l), c]);
            }
            turn += 1;
            continue;
        }
        let start = draw.of(&[open, close, high, low, (open + close) / 2])
            + draw.of(&[0, 0, 1, -5, 60, -60]);
        let size = draw.of(&[0, 1, 4, 20, 90, (close - open).abs()]);
        let rises = match start {
            ..7_500 => true,
            12_501.. => false,
            _ => draw.one_in(2),
        };
        let stop = if draw.one_in(8) {
            draw.of(&[open, close])
        } else {
            start + if rises { size } else { -size }
        };
        candles.push([
            start,
            start.max(stop) + draw.of(&[0, 1, 3, 25, 80]),
            start.min(stop) - draw.of(&[0, 1, 3, 25, 80]),
            stop,
        ]);
    }
    candles.truncate(bars);
    candles
        .iter()
        .map(|bar| bar.map(|cents| f64::from(cents) / 100.0))
        .collect()
}

/// Bars on which 0.0 and -0.0 tie for the maximum, the minimum or both.
fn draw_zeros(draw: &mut Draw, bars: usize) -> Vec<Bar> {
    let choices: [&[f64]; 4] = [
        &[0.0, -0.0],
        &[0.0, -0.0, 0.0, -0.0, 1.0],
        &[0.0, -0.0, 0.0, -0.0, -1.0],
        &[0.0, -0.0, 1.0, -1.0],
    ];
    let values = draw.of(&choices);
    (0..bars)
        .map(|_| [(); 4].map(|()| draw.of(values)))
        .collect()
}

fn draw_bars(draw: &mut Draw, kind: Kind, bars: usize) -> Vec<Bar> {
    if kind == Kind::Extremum {
        return draw_zeros(draw, bars);
    }
    let candles = draw_candles(draw, bars);
    let mut change = || (draw.within(0, 400) as f64 - 200.0) / 100.0;
    match kind {
        Kind::Bands | Kind::Candle | Kind::Extremum => candles,
        Kind::Volume => candles
            .iter()
            .map(|&[_, high, low, close]| [high, low, close, 100.0 * (change() + 2.0)])
            .collect(),
        Kind::Returns => candles
            .iter()
            .map(|_| [change(), change(), 0.0, 0.0])
            .collect(),
    }
}

/// Puts a value that spoils a running sum on some bars: on one input or on all,
/// often on the first bars, at which the sums of a window begin.
fn spoil(draw: &mut Draw, bars: &mut [Bar]) {
    if bars.is_empty() || draw.one_in(5) {
        return;
    }
    let last = bars.len() - 1;
    for _ in 0..draw.within(1, 4) {
        let most = if draw.one_in(2) { last.min(14) } else { last };
        let bar = &mut bars[draw.within(0, most)];
        let value = draw.of(&[
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e300,
            1e18,
            -0.0,
        ]);
        match draw.within(0, 4) {
            4 => *bar = [value; 4],
            place => bar[place] = value,
        }
    }
}

fn draw_case(draw: &mut Draw, class: Class) -> Case {
    // Short ones, some around the 64 bars of a tail, and long ones.
    let bars = match draw.within(0, 3) {
        0 => draw.within(0, 30),
        1 => draw.within(58, 82),
        _ => draw.within(90, 220),
    };
    // The bands of the MESA average need a period above its warm-up of 33 bars.
    let longest = if class.kind == Kind::Bands { 40 } else { 9 };
    let mut case = Case {
        class,
        periods: [longest, 9, 9].map(|most| draw.within(2, most)),
        bars: draw_bars(draw, class.kind, bars),
        steps: Vec::new(),
    };
    spoil(draw, &mut case.bars);
    for _ in 0..draw.within(0, 6) {
        let most = draw.of(&[0, 1, 1, 12, 70, 120]);
        let count = draw.within(0, most);
        case.steps.push(if draw.one_in(3) {
            Step::Ticks(count)
        } else {
            Step::Chunk(count)
        });
    }
    case
}

/// Cases with some bars less, made one at a time: a long series has too many to
/// hold, and to try, so that it first loses larger parts.
fn shorter(case: &Case) -> impl Iterator<Item = Case> + '_ {
    let bars = case.bars.len();
    let least = 1 + bars / 64;
    std::iter::successors(Some(bars), |size| Some(size / 2))
        .take_while(move |&size| size >= least)
        .flat_map(move |size| (0..bars).step_by(size).map(move |start| (start, size)))
        .map(move |(start, size)| {
            let mut less = case.clone();
            less.bars.drain(start..(start + size).min(bars));
            less
        })
}

/// Cases with one thing less: a step, or a part of a step or of a period.
fn simpler(case: &Case) -> Vec<Case> {
    let mut found = Vec::new();
    for (place, step) in case.steps.iter().enumerate() {
        let mut less = case.clone();
        less.steps.remove(place);
        found.push(less);
        let fewer = step.bars() / 2;
        if fewer < step.bars() {
            for bars in [fewer, step.bars() - 1] {
                let mut less = case.clone();
                less.steps[place] = match step {
                    Step::Chunk(_) => Step::Chunk(bars),
                    Step::Ticks(_) => Step::Ticks(bars),
                };
                found.push(less);
            }
        }
    }
    for place in 0..3 {
        if case.periods[place] > 2 {
            let mut less = case.clone();
            less.periods[place] -= 1;
            found.push(less);
        }
    }
    found
}

/// Long series for a class, each with one bad value in its first bars: before
/// the shortest window begins, or in it. A slice that ends 200 bars later must
/// still know it, or have forgotten it, as `append` does. After it come all the
/// shapes, each with both signs.
fn fixed(class: Class) -> Vec<Case> {
    if class.kind == Kind::Extremum {
        return long_zeros(class);
    }
    // The first chunk of the bands ends after the warm-up of the MESA average and
    // before that of the deviation.
    let (period, first): (usize, &[Step]) = match class.kind {
        Kind::Bands => (40, &[Step::Chunk(36), Step::Chunk(164)]),
        _ => (4, &[Step::Chunk(200)]),
    };
    let mut cases = Vec::new();
    // The three stars have a sum that begins at bar 0 and one that begins at bar 2.
    for place in [1, 2, 8] {
        for (value, inputs) in [
            (1.0, 1..2),
            (f64::NAN, 0..1),
            (f64::NAN, 1..2),
            (f64::INFINITY, 1..2),
            (1e18, 1..2),
            (-0.0, 1..2),
            // A bar without a range: a sum that adds its high alone is lost.
            (1e18, 0..4),
        ] {
            let mut bars = draw_bars(&mut Draw::new(SEED), class.kind, 800);
            bars[place][inputs].fill(value);
            cases.push(Case {
                class,
                periods: [period, 3, 3],
                bars,
                steps: [first, &[Step::Ticks(3), Step::Chunk(0)]].concat(),
            });
        }
    }
    cases
}

/// Zeros for more than two tiles of the bulk kernel, which are of 16,384 bars less
/// one window, with a NaN beside them now and then in the second series.
fn long_zeros(class: Class) -> Vec<Case> {
    let mut cases = Vec::new();
    for period in [2, 3, 15, 201] {
        let mut draw = Draw::new(SEED + period as u64);
        let clean = draw_zeros(&mut draw, 36_000);
        let mut spoiled = clean.clone();
        for bar in spoiled.iter_mut().step_by(997) {
            bar[draw.within(0, 2)] = f64::NAN;
        }
        for bars in [clean, spoiled] {
            cases.push(Case {
                class,
                periods: [period, 2, 2],
                bars,
                steps: vec![Step::Chunk(20_000), Step::Ticks(5)],
            });
        }
    }
    cases
}

/// Tries the fixed cases of every class, then drawn ones, and reports the
/// smallest that fails. `keeps` says what is wrong with a case.
pub fn rule(id: &str, classes: &[Class], keeps: impl Fn(&Case) -> Result<(), String>) {
    let read = |name: &str, usual: u64| {
        std::env::var(name).map_or(usual, |text| text.parse().expect("a whole number"))
    };
    let (count, seed) = (read("LOGIC_CASES", USUAL_CASES), read("LOGIC_SEED", SEED));
    let drawn = (0..count).map(|number| {
        let mut draw = Draw::new(seed ^ number.wrapping_mul(0xD134_2543_DE82_EF95));
        draw_case(&mut draw, classes[number as usize % classes.len()])
    });
    for mut case in classes.iter().copied().flat_map(fixed).chain(drawn) {
        let Err(mut why) = keeps(&case) else {
            continue;
        };
        loop {
            let next = shorter(&case)
                .chain(simpler(&case))
                .find_map(|less| keeps(&less).err().map(|reason| (less, reason)));
            let Some((less, reason)) = next else {
                break;
            };
            (case, why) = (less, reason);
        }
        panic!("{id}: {why}; {case:?}; smallest of its kind, seed {seed}");
    }
}
