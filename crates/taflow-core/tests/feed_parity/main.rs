//! The rules for feeding a class in bulk, in chunks, bar by bar and again after
//! a reset, on the real code.
//!
//! `logic.json` holds the rules. A failure starts with the ID of its rule. The
//! classes with a rolling extremum have rules of their own in `nan_extrema_rules`;
//! here is only what they do with 0.0 and -0.0.

mod cases;
mod subjects;

use cases::{part, rule, Case, Step};
use subjects::{classes, extrema, row, Bar, Row, Subject};

/// Every NaN counts as the same one; else every bit counts.
fn same(left: f64, right: f64) -> bool {
    left.to_bits() == right.to_bits() || (left.is_nan() && right.is_nan())
}

fn same_row(left: Row, right: Row) -> bool {
    left.iter()
        .zip(right)
        .all(|(&left, right)| same(left, right))
}

fn same_value(left: Option<Row>, right: Option<Row>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => same_row(left, right),
        (left, right) => left.is_none() && right.is_none(),
    }
}

fn compare(way: &str, got: &[Row], wanted: &[Row]) -> Result<(), String> {
    if got.len() != wanted.len() {
        return Err(format!(
            "{way}: {} bars, expected {}",
            got.len(),
            wanted.len()
        ));
    }
    match (0..got.len()).find(|&bar| !same_row(got[bar], wanted[bar])) {
        Some(bar) => Err(format!(
            "{way}, bar {bar}: expected {:?}, got {:?}",
            wanted[bar], got[bar]
        )),
        None => Ok(()),
    }
}

fn compare_value(way: &str, got: Option<Row>, wanted: Option<Row>) -> Result<(), String> {
    if same_value(got, wanted) {
        return Ok(());
    }
    Err(format!("{way}: expected the value {wanted:?}, got {got:?}"))
}

/// The history that one bar at a time gives.
fn tick_all(state: &mut dyn Subject, case: &Case) -> Vec<Row> {
    case.bars.iter().map(|&bar| state.tick(bar).1).collect()
}

/// Feeds the steps of a case, and calls `after` with the state, the history so
/// far and the name of the step.
fn feed_steps(
    state: &mut dyn Subject,
    case: &Case,
    mut after: impl FnMut(&mut dyn Subject, &[Row], &str) -> Result<(), String>,
) -> Result<Vec<Row>, String> {
    let (columns, mut rows) = (case.columns(), Vec::new());
    for (step, start, end) in case.parts() {
        match step {
            Step::Chunk(_) => rows.extend(state.feed(part(&columns, start, end))),
            Step::Ticks(_) => {
                rows.extend(case.bars[start..end].iter().map(|&bar| state.tick(bar).1));
            }
        }
        after(state, &rows, &format!("after bars {start}..{end}"))?;
    }
    Ok(rows)
}

/// R1: one slice, the steps, one bar at a time and a replay of each of them.
fn is_the_same_on_every_way(case: &Case) -> Result<(), String> {
    let columns = case.columns();
    let whole = part(&columns, 0, case.bars.len());
    let mut bulk = case.new_state();
    let wanted = bulk.feed(whole);
    let mut ticked = case.new_state();
    compare("tick against bulk", &tick_all(&mut *ticked, case), &wanted)?;
    let mut mixed = case.new_state();
    let rows = feed_steps(&mut *mixed, case, |_, _, _| Ok(()))?;
    compare("steps against bulk", &rows, &wanted)?;
    for mut state in [bulk, ticked, mixed] {
        state.restart();
        compare("bulk after a reset", &state.feed(whole), &wanted)?;
        state.restart();
        compare("tick after a reset", &tick_all(&mut *state, case), &wanted)?;
    }
    Ok(())
}

/// R2: an empty chunk after each step gives no bar, leaves the value, and
/// nothing after it is another number.
fn an_empty_chunk_changes_nothing(case: &Case) -> Result<(), String> {
    let wanted = feed_steps(&mut *case.new_state(), case, |_, _, _| Ok(()))?;
    let mut state = case.new_state();
    let empty = |state: &mut dyn Subject, place: &str| {
        let before = state.latest();
        let rows = state.feed([&[]; 4]);
        compare(&format!("an empty chunk {place}"), &rows, &[])?;
        compare_value(&format!("an empty chunk {place}"), state.latest(), before)
    };
    empty(&mut *state, "at the start")?;
    let rows = feed_steps(&mut *state, case, |state, _, place| empty(state, place))?;
    compare("with empty chunks", &rows, &wanted)
}

/// R3: the value is the last row of the history, `None` only where that row says
/// that there is no result, and the same on every way.
fn the_value_is_the_last_row(case: &Case) -> Result<(), String> {
    let silent = case.class.silent;
    let mut values = vec![None];
    let mut ticked = case.new_state();
    compare_value("a new state", ticked.latest(), None)?;
    for (number, &bar) in case.bars.iter().enumerate() {
        let (returned, row) = ticked.tick(bar);
        let value = ticked.latest();
        compare_value(&format!("append of bar {number}"), returned, value)?;
        if !same_row(value.unwrap_or(silent), row) {
            return Err(format!(
                "bar {number}: the history has {row:?}, value is {value:?}"
            ));
        }
        values.push(value);
    }
    feed_steps(&mut *case.new_state(), case, |state, rows, place| {
        let (value, last) = (state.latest(), rows.last().copied().unwrap_or(silent));
        if !same_row(value.unwrap_or(silent), last) {
            return Err(format!(
                "{place}: the history has {last:?}, value is {value:?}"
            ));
        }
        compare_value(place, value, values[rows.len()])
    })?;
    Ok(())
}

/// R4: after a reset in the middle, each bar gives what a new state gives.
fn a_reset_state_is_a_new_one(case: &Case) -> Result<(), String> {
    let used = |feed_in_steps: bool| -> Result<Box<dyn Subject>, String> {
        let mut state = case.new_state();
        if feed_in_steps {
            feed_steps(&mut *state, case, |_, _, _| Ok(()))?;
        } else {
            for &bar in &case.bars[..case.bars.len() / 2] {
                state.tick(bar);
            }
        }
        state.restart();
        Ok(state)
    };
    for feed_in_steps in [false, true] {
        let (mut state, mut new) = (used(feed_in_steps)?, case.new_state());
        compare_value("after a reset", state.latest(), new.latest())?;
        for (number, &bar) in case.bars.iter().enumerate() {
            let (got, wanted) = (state.tick(bar), new.tick(bar));
            compare("tick after a reset", &[got.1], &[wanted.1])
                .map_err(|why| format!("{why} (of bar {number})"))?;
            compare_value("tick after a reset", state.latest(), new.latest())?;
        }
        let (mut state, mut new) = (used(feed_in_steps)?, case.new_state());
        let got = feed_steps(&mut *state, case, |_, _, _| Ok(()))?;
        let wanted = feed_steps(&mut *new, case, |_, _, _| Ok(()))?;
        compare("steps after a reset", &got, &wanted)?;
        compare_value("steps after a reset", state.latest(), new.latest())?;
    }
    Ok(())
}

/// The extremum of each full window of one series: the newest of equal values, and
/// NaN if the window holds a NaN. `beats` says that a value is a better one.
fn newest(bars: &[Bar], place: usize, period: usize, beats: fn(&f64, &f64) -> bool) -> Vec<f64> {
    let series: Vec<f64> = bars.iter().map(|bar| bar[place]).collect();
    let extremum = |window: &[f64]| {
        window.iter().copied().reduce(|best, value| {
            let keeps = best.is_nan() || beats(&best, &value);
            if keeps {
                best
            } else {
                value
            }
        })
    };
    (1..=series.len())
        .map(|end| end.checked_sub(period).map(|start| &series[start..end]))
        .map(|window| window.and_then(extremum).unwrap_or(f64::NAN))
        .collect()
}

/// R5: bulk, chunks and tick take the newest of 0.0 and -0.0, by a fresh look at
/// every window for the classes whose outputs are the extrema.
fn the_newest_zero_is_the_extremum(case: &Case) -> Result<(), String> {
    is_the_same_on_every_way(case)?;
    let period = case.periods[0] - 1;
    let highest = |place| newest(&case.bars, place, period, f64::gt);
    let lowest = |place| newest(&case.bars, place, period, f64::lt);
    let [first, second] = match case.class.name {
        "RollingMaximum" => [highest(0), highest(0)],
        "RollingMinimum" => [lowest(1), lowest(1)],
        "RollingMinMax" => [lowest(0), highest(0)],
        "Donchian" => [highest(0), lowest(1)],
        _ => return Ok(()),
    };
    let wanted: Vec<Row> = first
        .into_iter()
        .zip(second)
        .map(|(a, b)| row([a, b]))
        .collect();
    let columns = case.columns();
    let bulk = case.new_state().feed(part(&columns, 0, case.bars.len()));
    compare("bulk against each window", &bulk, &wanted)
}

#[test]
fn taf14_r1_every_way_gives_the_same_bits() {
    rule("TAF14-R1", &classes(), is_the_same_on_every_way);
}

#[test]
fn taf14_r2_an_empty_chunk_changes_nothing() {
    rule("TAF14-R2", &classes(), an_empty_chunk_changes_nothing);
}

#[test]
fn taf14_r3_the_value_is_the_last_element_of_the_history() {
    rule("TAF14-R3", &classes(), the_value_is_the_last_row);
}

#[test]
fn taf14_r4_a_state_after_a_reset_is_a_new_one() {
    rule("TAF14-R4", &classes(), a_reset_state_is_a_new_one);
}

#[test]
fn taf14_r5_the_newest_of_two_zeros_is_the_extremum() {
    rule("TAF14-R5", &extrema(), the_newest_zero_is_the_extremum);
}
