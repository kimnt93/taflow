//! Drawn cases, the smallest one that fails, and how many are tried.
//!
//! `LOGIC_CASES` is the number of drawn cases of a rule, `LOGIC_SEED` the seed.

use std::fmt::Debug;
use std::panic::{catch_unwind, AssertUnwindSafe};

const CASES: u64 = 4_000;
const SEED: u64 = 0x5EED_0016;

/// SplitMix64: enough to draw cases, and the same on every computer.
pub struct Draw(u64);

impl Draw {
    pub fn seeded(seed: u64) -> Self {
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
}

/// Runs `keeps`, and turns a panic into what is wrong with the case.
fn outcome<C>(keeps: &impl Fn(&C) -> Result<(), String>, case: &C) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| keeps(case))).unwrap_or_else(|panic| {
        let text = panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
        Err(format!("panicked with {:?}", text.unwrap_or_default()))
    })
}

/// Tries drawn cases, and reports the smallest that fails.
///
/// `draw` makes the case with a number, `smaller` gives cases with one thing less,
/// and `keeps` says what is wrong with a case.
pub fn rule<C: Debug>(
    id: &str,
    draw: impl Fn(&mut Draw, usize) -> C,
    smaller: impl Fn(&C) -> Vec<C>,
    keeps: impl Fn(&C) -> Result<(), String>,
) {
    let read = |name: &str, usual: u64| {
        std::env::var(name).map_or(usual, |text| text.parse().expect("a whole number"))
    };
    let (count, seed) = (read("LOGIC_CASES", CASES), read("LOGIC_SEED", SEED));
    for number in 0..count {
        let mut numbers = Draw::seeded(seed ^ number.wrapping_mul(0xD134_2543_DE82_EF95));
        let mut case = draw(&mut numbers, number as usize);
        let Err(mut why) = outcome(&keeps, &case) else {
            continue;
        };
        while let Some((less, reason)) = smaller(&case)
            .into_iter()
            .find_map(|less| outcome(&keeps, &less).err().map(|reason| (less, reason)))
        {
            (case, why) = (less, reason);
        }
        panic!("{id}: {why}; {case:?}; smallest of case {number}, seed {seed}");
    }
}
