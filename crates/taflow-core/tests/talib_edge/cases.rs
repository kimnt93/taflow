//! Drawn cases, and the smallest one that fails.

use super::ways::Bar;

const SEED: u64 = 0x5EED_0017;
const CASES: u64 = 6_000;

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

/// The same case without some of its bars or without one of its chunks.
fn smaller(bars: &[Bar], chunks: &[usize]) -> Vec<(Vec<Bar>, Vec<usize>)> {
    let mut found = Vec::new();
    let mut size = bars.len();
    while size > 0 {
        for start in (0..bars.len()).step_by(size) {
            let mut less = bars.to_vec();
            less.drain(start..bars.len().min(start + size));
            found.push((less, chunks.to_vec()));
        }
        size /= 2;
    }
    for place in 0..chunks.len() {
        let mut less = chunks.to_vec();
        less.remove(place);
        found.push((bars.to_vec(), less));
    }
    found
}

/// Tries drawn cases and reports the smallest that fails.
///
/// `keeps` gets the bars and the lengths of the chunks, and says what is wrong.
pub fn drawn(
    id: &str,
    draw_bars: impl Fn(&mut Draw) -> Vec<Bar>,
    keeps: impl Fn(&[Bar], &[usize]) -> Result<(), String>,
) {
    let read = |name: &str, usual: u64| {
        std::env::var(name).map_or(usual, |text| text.parse().expect("a whole number"))
    };
    let (count, seed) = (read("LOGIC_CASES", CASES), read("LOGIC_SEED", SEED));
    for number in 0..count {
        let mut draw = Draw(seed ^ number.wrapping_mul(0xD134_2543_DE82_EF95));
        let mut bars = draw_bars(&mut draw);
        let mut chunks: Vec<usize> = (0..draw.within(0, 5)).map(|_| draw.within(0, 14)).collect();
        let Err(mut why) = keeps(&bars, &chunks) else {
            continue;
        };
        while let Some(((less, parts), reason)) = smaller(&bars, &chunks)
            .into_iter()
            .find_map(|case| keeps(&case.0, &case.1).err().map(|reason| (case, reason)))
        {
            (bars, chunks, why) = (less, parts, reason);
        }
        panic!(
            "{id}: {why}; {bars:?}, chunks {chunks:?} and the rest; \
             smallest of case {number}, seed {seed}"
        );
    }
}
