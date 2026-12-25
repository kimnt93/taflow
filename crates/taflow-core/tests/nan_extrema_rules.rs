//! The rules for a NaN in the window of a rolling extremum, on the real code.
//!
//! `logic.json` holds the rules. A failure starts with the ID of its rule.

mod nan_extrema;

use nan_extrema::cases::{averaged, rule, Case};
use nan_extrema::reference::expected;
use nan_extrema::subjects::{make, Average, Class, Parameters, Row, CLASSES};

const NAN: f64 = f64::NAN;

/// The bars after which the class has seen a full window in one slice.
fn bulk_bars(case: &Case, first_chunk: usize) -> usize {
    let mut before = case.parameters.period;
    if case.class == Class::StochasticRelativeStrengthIndex {
        before += case.parameters.rsi;
    }
    if first_chunk >= before {
        first_chunk
    } else {
        0
    }
}

/// The length of the first chunk that is not empty.
fn first_chunk(case: &Case) -> usize {
    let splits = case.splits();
    let first = splits.iter().find(|(start, end)| end > start);
    first.map_or(0, |(start, end)| end - start)
}

/// The histories hold NaN in the warm-up, and the averages 0 in unused places.
fn history(rows: &[Option<Row>], class: Class) -> Vec<Row> {
    let warm_up = match class {
        Class::Donchian => [NAN; 3],
        Class::RollingMinMax
        | Class::Aroon
        | Class::FastStochasticOscillator
        | Class::StochasticOscillator
        | Class::StochasticRelativeStrengthIndex => [NAN, NAN, 0.0],
        _ => [NAN, 0.0, 0.0],
    };
    rows.iter().map(|row| row.unwrap_or(warm_up)).collect()
}

/// Every NaN counts as the same one; else every bit counts.
fn same_bits(left: f64, right: f64) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}

/// Like [`same_bits`], but 0.0 and -0.0 are the same: see [`expected`]. By the
/// decision on issue 12, R1 does not cover the sign of a zero.
fn same_number(left: f64, right: f64) -> bool {
    left == right || same_bits(left, right)
}

type Same = fn(f64, f64) -> bool;

fn compare(way: &str, got: &[Row], wanted: &[Row], same: Same) -> Result<(), String> {
    if got.len() != wanted.len() {
        return Err(format!(
            "{way}: {} bars, expected {}",
            got.len(),
            wanted.len()
        ));
    }
    for (bar, (got, wanted)) in got.iter().zip(wanted).enumerate() {
        if !got
            .iter()
            .zip(wanted)
            .all(|(&got, &wanted)| same(got, wanted))
        {
            return Err(format!(
                "{way}, bar {bar}: expected {wanted:?}, got {got:?}"
            ));
        }
    }
    Ok(())
}

fn compare_values(
    way: &str,
    got: &[Option<Row>],
    wanted: &[Option<Row>],
    same: Same,
) -> Result<(), String> {
    for (bar, (got, wanted)) in got.iter().zip(wanted).enumerate() {
        if got.is_some() != wanted.is_some() {
            return Err(format!(
                "{way}, bar {bar}: expected {wanted:?}, got {got:?}"
            ));
        }
    }
    let rows = |values: &[Option<Row>]| {
        values
            .iter()
            .map(|value| value.unwrap_or([0.0; 3]))
            .collect::<Vec<_>>()
    };
    compare(way, &rows(got), &rows(wanted), same)
}

fn tick(state: &mut dyn nan_extrema::subjects::Subject, case: &Case) -> Vec<Option<Row>> {
    let [high, low, close] = case.bars();
    (0..case.len())
        .map(|bar| state.tick([high[bar], low[bar], close[bar]]))
        .collect()
}

/// R2 and R3: bulk, chunks and tick give what a fresh look at each window gives.
fn is_brute_force(case: &Case) -> Result<(), String> {
    let new = || make(case.class, &case.parameters);
    let want = |bulk| expected(case.class, &case.parameters, case.bars(), bulk);

    compare_values("tick", &tick(&mut *new(), case), &want(0), same_bits)?;
    let whole = new().feed(case.bars());
    let wanted = history(&want(bulk_bars(case, case.len())), case.class);
    compare("bulk", &whole, &wanted, same_bits)?;
    let mut state = new();
    let chunks: Vec<Row> = case
        .splits()
        .iter()
        .flat_map(|&(start, end)| state.feed(case.part(start, end)))
        .collect();
    let wanted = history(&want(bulk_bars(case, first_chunk(case))), case.class);
    compare("chunks", &chunks, &wanted, same_bits)
}

/// R1: every way to feed a class gives the row that the others give. When 0.0 and
/// -0.0 tie for the extremum, bulk and tick may return either one, as before: the
/// decision on issue 12 leaves the sign to issue 13.
fn is_the_same_on_every_way(case: &Case) -> Result<(), String> {
    let new = || make(case.class, &case.parameters);
    let mut whole = new();
    let bulk = whole.feed(case.bars());
    let mut ticked = new();
    let values = tick(&mut *ticked, case);
    compare(
        "tick against bulk",
        &history(&values, case.class),
        &bulk,
        same_number,
    )?;
    let last = values.last().copied().flatten();
    compare_values("value after bulk", &[whole.latest()], &[last], same_number)?;
    compare_values("value after a tick", &[ticked.latest()], &[last], same_bits)?;

    let mut chunked = new();
    let (mut rows, mut value) = (Vec::new(), None);
    for (start, end) in case.splits() {
        rows.extend(chunked.feed(case.part(start, end)));
        if end > start {
            value = values[end - 1];
        }
        compare_values(
            "value after a chunk",
            &[chunked.latest()],
            &[value],
            same_number,
        )?;
    }
    compare("chunks against bulk", &rows, &bulk, same_number)?;

    for mut state in [whole, ticked, chunked] {
        state.restart();
        compare_values("value after reset", &[state.latest()], &[None], same_bits)?;
        let again = state.feed(case.bars());
        compare("bulk after reset", &again, &bulk, same_bits)?;
        state.restart();
        let again = tick(&mut *state, case);
        compare_values("tick after reset", &again, &values, same_bits)?;
    }
    Ok(())
}

/// A case of one series: every input is `close`.
fn one_series(class: Class, period: usize, close: &[f64], chunks: &[usize]) -> Case {
    Case {
        class,
        parameters: Parameters {
            period,
            averages: [(0, 3); 2],
            rsi: 2,
        },
        high: close.to_vec(),
        low: close.to_vec(),
        close: close.to_vec(),
        chunks: chunks.to_vec(),
    }
}

/// The series of the issue, one with a NaN on each end, and one in which the
/// next NaN comes when the last one leaves, for every class.
fn fixed() -> Vec<Case> {
    let series: [&[f64]; 4] = [
        &[1.0, NAN, 5.0, 2.0, 3.0, 4.0],
        &[NAN, 1.0, 2.0, 2.0, 0.0, -0.0, 1.0, NAN],
        &[
            3.0, NAN, 1.0, 4.0, NAN, 1.0, 5.0, 9.0, 2.0, 6.0, 5.0, 3.0, 5.0, 8.0,
        ],
        &[-0.0, -0.0, 0.0, 0.0, -0.0, -0.0, 0.0],
    ];
    let mut cases = Vec::new();
    for class in CLASSES {
        for period in [2, 3] {
            for close in series {
                cases.push(one_series(class, period, close, &[4]));
            }
        }
    }
    cases
}

#[test]
fn taf05_r1_every_way_gives_the_same_bits() {
    rule("TAF05-R1", &CLASSES, &fixed(), is_the_same_on_every_way);
}

#[test]
fn taf05_r2_an_extremum_is_brute_force_over_its_window() {
    rule("TAF05-R2", &CLASSES, &fixed(), is_brute_force);
}

/// One missing high of a stochastic with periods of 5, 3 and 3, and a second one
/// that comes before the averages have a value again.
fn gap(kinds: [i32; 2], missing: &[usize]) -> Case {
    let close: Vec<f64> = (0..120).map(|bar| ((bar * 7) % 13) as f64).collect();
    let mut case = one_series(Class::StochasticOscillator, 5, &close, &[45, 3]);
    case.parameters.averages = kinds.map(|kind| (kind, 3));
    case.high.iter_mut().for_each(|value| *value += 1.0);
    case.low.iter_mut().for_each(|value| *value -= 1.0);
    for &bar in missing {
        case.high[bar] = NAN;
    }
    case
}

#[test]
fn taf05_r3_the_averages_start_again_after_the_gap() {
    let mut fixed = Vec::new();
    for kind in 0..9 {
        for missing in [&[40][..], &[40, 47], &[2], &[40, 41, 46]] {
            for class in averaged() {
                let mut case = gap([kind, kind], missing);
                case.class = class;
                fixed.push(case);
            }
        }
    }
    rule("TAF05-R3", &averaged(), &fixed, |case| {
        is_brute_force(case)?;
        is_the_same_on_every_way(case)
    });
}

/// The example of the issue, as numbers.
#[test]
fn a_maximum_is_right_again_when_the_nan_has_left() {
    let case = one_series(
        Class::RollingMaximum,
        3,
        &[1.0, NAN, 5.0, 2.0, 3.0, 4.0],
        &[],
    );
    let got = tick(&mut *make(case.class, &case.parameters), &case);
    let wanted = [None, None, Some(NAN), Some(NAN), Some(5.0), Some(4.0)];
    let wanted = wanted.map(|value| value.map(|value| [value, 0.0, 0.0]));
    compare_values("tick", &got, &wanted, same_bits).unwrap();
}

/// R1 does not cover the sign of a zero: here the signs of bulk and tick may
/// differ, the numbers may not.
#[test]
fn a_tie_of_zeros_is_the_same_number_in_bulk_and_tick() {
    let close = [NAN, -0.0, 0.0, -0.0, 0.0, -0.0];
    let case = one_series(Class::RollingMaximum, 3, &close, &[]);
    let new = || make(case.class, &case.parameters);
    let bulk = new().feed(case.bars());
    let ticks = history(&tick(&mut *new(), &case), case.class);
    compare("tick against bulk", &ticks, &bulk, same_number).unwrap();
}

/// STOCH(5, 3, 3) with a NaN in the high of bar 40: 5 bars until it has left, and
/// 2 + 2 more for the two averages. After that the simple averages are those of
/// the series without the gap.
#[test]
fn a_stochastic_is_silent_for_nine_bars_after_one_missing_high() {
    let averages: [Average; 2] = [(0, 3), (0, 3)];
    let (hole, clean) = (gap([0, 0], &[40]), gap([0, 0], &[]));
    assert_eq!(hole.parameters.averages, averages);
    let rows = |case: &Case| make(case.class, &case.parameters).feed(case.bars());
    let (hole, clean) = (rows(&hole), rows(&clean));
    let silent: Vec<usize> = (8..120).filter(|&bar| hole[bar][0].is_nan()).collect();
    assert_eq!(silent, (40..49).collect::<Vec<_>>());
    for bar in 49..120 {
        for output in 0..2 {
            let (got, wanted) = (hole[bar][output], clean[bar][output]);
            assert!((got - wanted).abs() < 1e-9, "bar {bar}: {got} and {wanted}");
        }
    }
}

/// The bulk kernel works in tiles of about 16,000 bars. A NaN on both sides of a
/// border, and one in the first bar of the longer window, change nothing else.
#[test]
fn a_nan_beside_the_border_of_a_tile_stays_in_its_windows() {
    let mut state = 7_u64;
    let clean: Vec<f64> = (0..40_000)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            ((state >> 33) % 1_000) as f64
        })
        .collect();
    for period in [2, 14, 200, 5_000] {
        for class in CLASSES {
            let mut close = clean.clone();
            for bar in [16_100, 16_382, 16_384, 20_001, 32_700] {
                close[bar] = NAN;
            }
            let case = one_series(class, period, &close, &[]);
            let ticks = tick(&mut *make(class, &case.parameters), &case);
            let bulk = make(class, &case.parameters).feed(case.bars());
            compare("bulk", &bulk, &history(&ticks, class), same_bits)
                .unwrap_or_else(|why| panic!("{class:?}({period}): {why}"));
        }
    }
}
