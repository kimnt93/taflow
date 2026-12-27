//! The definitions that a caller can choose, each against a search written from
//! its rule.
//!
//! `logic.json` holds the rules. A failure starts with the ID of its rule.

mod cases;
#[path = "../input_contract/draw.rs"]
mod draw;
mod equity;
mod events;
mod every_way;
mod published;
mod volume;

use cases::{differs, shorter};
use draw::rule;
use taflow::indicators::{BarsSince, BeforeFirst};
use taflow::stream::{session_changes, session_flags};

/// R8: the bars back to the latest true condition, found by looking back.
fn counts_from_a_true_condition(conditions: &[bool]) -> Result<(), String> {
    for before_first in [BeforeFirst::Nan, BeforeFirst::Zero] {
        let mut state = BarsSince::new().with_before_first(before_first);
        for (bar, &condition) in conditions.iter().enumerate() {
            let since = conditions[..=bar].iter().rev().position(|&is_true| is_true);
            let wanted = match before_first {
                BeforeFirst::Nan => since,
                BeforeFirst::Zero => since.or(Some(bar)),
            };
            let (got, wanted) = (state.append(condition), wanted.map(|bars| bars as f64));
            if got != wanted {
                return Err(format!("{before_first:?}, {}", differs(bar, wanted, got)));
            }
        }
    }
    Ok(())
}

#[test]
fn taf08_r8_no_count_before_the_first_true_condition() {
    let answers = |before_first| {
        let mut state = BarsSince::new().with_before_first(before_first);
        [false, false, true, false].map(|condition| state.append(condition))
    };
    assert_eq!(
        answers(BeforeFirst::Nan),
        [None, None, Some(0.0), Some(1.0)],
        "TAF08-R8: nan"
    );
    assert_eq!(
        answers(BeforeFirst::Zero),
        [Some(0.0), Some(1.0), Some(0.0), Some(1.0)],
        "TAF08-R8: zero"
    );
    rule(
        "TAF08-R8",
        |draw, _| {
            let rare = draw.within(1, 12);
            (0..draw.within(0, 30)).map(|_| draw.one_in(rare)).collect()
        },
        |conditions: &Vec<bool>| shorter(conditions),
        |conditions| counts_from_a_true_condition(conditions),
    );
}

/// R16: a slice in two chunks and an empty one gives what one bar at a time gives.
fn slices_count_the_same(conditions: &[bool]) -> Result<(), String> {
    for before_first in [BeforeFirst::Nan, BeforeFirst::Zero] {
        let new = || BarsSince::new().with_before_first(before_first);
        let mut ticked = new();
        let wanted: Vec<_> = conditions.iter().map(|&bar| ticked.append(bar)).collect();
        for cut in 0..=conditions.len() {
            let (mut state, mut counts) = (new(), Vec::new());
            for part in [&conditions[..cut], &[], &conditions[cut..]] {
                state.extend_slice_into(part, &mut counts);
            }
            let got: Vec<_> = counts
                .iter()
                .map(|count| (!count.is_nan()).then_some(*count))
                .collect();
            if got != wanted || state.value() != ticked.value() {
                return Err(format!("{before_first:?}, cut at {cut}: {got:?}"));
            }
            if state.append(false) != ticked.clone().append(false) {
                return Err(format!("{before_first:?}, cut at {cut}: the next bar"));
            }
        }
    }
    Ok(())
}

#[test]
fn taf08_r16_a_slice_of_conditions_gives_the_same_counts() {
    rule(
        "TAF08-R16",
        |draw, _| {
            let rare = draw.within(1, 12);
            (0..draw.within(0, 20)).map(|_| draw.one_in(rare)).collect()
        },
        |conditions: &Vec<bool>| shorter(conditions),
        |conditions| slices_count_the_same(conditions),
    );
}

/// R12: two integers are the same session only when all their digits are.
fn integers_keep_their_digits(ids: &[i64]) -> Result<(), String> {
    let digits: Vec<String> = ids.iter().map(i64::to_string).collect();
    let wanted: Vec<bool> = (0..ids.len())
        .map(|bar| bar == 0 || digits[bar] != digits[bar - 1])
        .collect();
    let positive: Vec<u64> = ids.iter().map(|&id| id.abs_diff(i64::MIN)).collect();
    for (kind, got) in [
        ("signed", session_changes(ids)),
        ("unsigned", session_changes(&positive)),
    ] {
        if got != wanted {
            return Err(format!("{kind}: expected {wanted:?}, got {got:?}"));
        }
    }
    Ok(())
}

#[test]
fn taf08_r12_integer_sessions_are_compared_exactly() {
    let large = 1_000_000_000_000_000_000_i64;
    assert_eq!(
        session_changes(&[large, large + 1]),
        [true, true],
        "TAF08-R12"
    );
    assert_eq!(
        session_flags(&[f64::NAN, f64::NAN, 1.0, 1.0, -0.0, 0.0]),
        [true, true, true, false, true, false],
        "TAF08-R12: floats as before"
    );
    rule(
        "TAF08-R12",
        |draw, _| {
            let start = draw.of(&[0, 1 << 53, large, i64::MAX - 3, i64::MIN]);
            (0..draw.within(0, 12))
                .map(|_| start + draw.within(0, 3) as i64)
                .collect()
        },
        |ids: &Vec<i64>| shorter(ids),
        |ids| integers_keep_their_digits(ids),
    );
}
