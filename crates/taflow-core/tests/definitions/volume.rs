//! R9: a volume profile whose bins stay where they are.

use std::collections::BTreeMap;

use super::cases::{near, shorter, walk};
use super::draw::rule;
use taflow::indicators::{SessionVolumeLevels, SessionVolumeLevelsValue};

/// One bar in whole ticks. `None` stands for what books no volume.
#[derive(Debug, Clone, Copy)]
struct Bar {
    close: Option<i64>,
    volume: Option<u64>,
    /// Which of the closes or volumes that book nothing is sent.
    bad: usize,
    anchor: bool,
}

#[derive(Debug, Clone)]
struct Case {
    /// Ticks in a price of 1.
    ticks: i64,
    /// Ticks in a bin.
    width: i64,
    /// Eighths of the volume in the value area.
    eighths: u64,
    bars: Vec<Bar>,
}

/// The levels by the definition: every bin of the range, one step at a time.
///
/// Whole numbers only: twice each level in ticks.
fn search(case: &Case, session: &[Bar]) -> Option<[i64; 3]> {
    let mut booked = BTreeMap::new();
    for bar in session {
        if let (Some(close), Some(volume)) = (bar.close, bar.volume) {
            *booked.entry(close.div_euclid(case.width)).or_insert(0) += volume;
        }
    }
    let (&first, &last) = (booked.keys().next()?, booked.keys().last()?);
    let volume = |bin: i64| booked.get(&bin).copied().unwrap_or(0);
    let most = (first..=last).map(volume).max()?;
    let fullest = (first..=last).find(|&bin| volume(bin) == most)?;
    let total: u64 = booked.values().sum();
    let (mut low, mut high, mut held) = (fullest, fullest, most);
    while held * 8 < total * case.eighths {
        let is_below = low > first && (high == last || volume(low - 1) >= volume(high + 1));
        if is_below {
            low -= 1;
            held += volume(low);
        } else {
            high += 1;
            held += volume(high);
        }
    }
    Some([fullest, high, low].map(|bin| (2 * bin + 1) * case.width))
}

fn levels(value: SessionVolumeLevelsValue) -> [Option<f64>; 3] {
    [
        value.point_of_control,
        value.value_area_high,
        value.value_area_low,
    ]
    .map(|level| (!level.is_nan()).then_some(level))
}

fn volume_stays_in_its_bin(case: &Case) -> Result<(), String> {
    let size = case.width as f64 / case.ticks as f64;
    let mut state = SessionVolumeLevels::with_bin_size(size, case.eighths as f64 / 8.0).unwrap();
    let mut start = 0;
    for (number, bar) in case.bars.iter().enumerate() {
        if bar.anchor {
            start = number;
        }
        let no_price = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300];
        let no_volume = [f64::NAN, f64::INFINITY, 0.0, -5.0];
        let close = bar
            .close
            .map_or(no_price[bar.bad], |ticks| ticks as f64 / case.ticks as f64);
        let volume = bar
            .volume
            .map_or(no_volume[bar.bad], |volume| volume as f64);
        // The range of the bar has no part in the rule.
        let got = levels(state.append(close + 1e6, f64::NAN, close, volume, bar.anchor));
        let wanted = search(case, &case.bars[start..=number]);
        for place in 0..3 {
            let wanted = wanted.map(|levels| levels[place] as f64 / (2 * case.ticks) as f64);
            if !near(got[place], wanted, 1e-12) {
                return Err(format!(
                    "bar {number}, level {place}: expected {wanted:?}, got {:?}",
                    got[place]
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn taf08_r9_volume_stays_at_its_price() {
    let mut state = SessionVolumeLevels::with_bin_size(1.0, 0.7).unwrap();
    state.append(101.0, 100.0, 100.5, 1.0, true);
    let last = state.append(200.0, 199.0, 199.5, 1_000_000.0, false);
    assert_eq!(last.point_of_control, 199.5, "TAF08-R9");
    // The lowest bin on a tie, and 0.3 in the bin from 0.3 in tenths.
    let mut state = SessionVolumeLevels::with_bin_size(0.1, 1.0).unwrap();
    state.append(0.0, 0.0, 0.5, 5.0, true);
    let last = state.append(0.0, 0.0, 0.3, 5.0, false);
    assert_eq!(
        (last.point_of_control, last.value_area_high),
        (3.5 * 0.1, 5.5 * 0.1),
        "TAF08-R9"
    );
    // Five floats below 0.9, more than rounding explains, so not in the bin from 0.9.
    let mut state = SessionVolumeLevels::with_bin_size(0.1, 1.0).unwrap();
    let price = (0..5).fold(0.9, |price: f64, _| price.next_down());
    let last = state.append(price, price, price, 5.0, true);
    assert_eq!(last.point_of_control, 8.5 * 0.1, "TAF08-R9: {price:?}");
    rule(
        "TAF08-R9",
        |draw, _| {
            let count = draw.within(0, 25);
            let step = draw.of(&[2, 6, 12]);
            let closes = walk(draw, count, step);
            let bars = closes.into_iter().map(|close| Bar {
                close: (!draw.one_in(15)).then_some(close - 20),
                volume: (!draw.one_in(15)).then(|| draw.of(&[1, 2, 2, 3, 5, 40])),
                bad: draw.within(0, 3),
                anchor: draw.one_in(12),
            });
            let bars = bars.collect();
            Case {
                ticks: draw.of(&[1, 4, 10, 100, 1_000]),
                width: draw.of(&[1, 1, 2, 3, 5, 7, 25]),
                eighths: draw.within(1, 8) as u64,
                bars,
            }
        },
        |case| {
            let with = |bars| Case {
                bars,
                ..case.clone()
            };
            shorter(&case.bars).into_iter().map(with).collect()
        },
        volume_stays_in_its_bin,
    );
}

/// 10^15 bins between the lowest and the highest price: a state that stores them,
/// or walks over them, does not return.
#[test]
fn taf08_r9_a_wide_range_costs_no_more_than_its_bars() {
    let mut state = SessionVolumeLevels::with_bin_size(1e-9, 1.0).unwrap();
    let mut last = None;
    for bar in 0..2_000 {
        let close = if bar % 2 == 0 { 0.0 } else { 1e6 };
        last = Some(state.append(close, close, close + bar as f64, 1.0, false));
    }
    let last = last.unwrap();
    assert!(
        (last.value_area_low - 0.0).abs() < 1e-6
            && (last.value_area_high - 1_001_999.0).abs() < 1e-6,
        "TAF08-R9: {last:?}"
    );
}

#[test]
fn a_bin_size_without_a_meaning_is_refused() {
    for size in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -0.0, -1.0] {
        let error = SessionVolumeLevels::with_bin_size(size, 0.7).unwrap_err();
        assert!(error.to_string().contains("bin_size"), "TAF08-R9: {error}");
    }
}
