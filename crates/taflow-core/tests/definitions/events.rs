//! R10: a flag for each zone. R13: a limit on open gaps. R14: a structure from
//! swings.

use super::cases::{differs, shorter, walk};
use super::draw::rule;
use taflow::indicators::{
    ActiveZoneList, BreakOfStructureChangeOfCharacter, FairValueGap, StructureFrom,
};

#[derive(Debug, Clone, Copy)]
enum Call {
    Add(i64, i64),
    Step(i64, Option<usize>),
}

/// R10: the flags by the definition, on zones with the step that added them.
fn flags_each_zone(calls: &[Call]) -> Result<(), String> {
    const MOST: usize = 4;
    let new = || ActiveZoneList::new(MOST).unwrap();
    let (mut flagged, mut advanced) = (new(), new());
    let mut zones: Vec<(i64, i64, usize)> = Vec::new();
    let mut steps = 0;
    for (number, &call) in calls.iter().enumerate() {
        match call {
            Call::Add(one, other) => {
                flagged.add(one as f64, other as f64, 0);
                advanced.add(one as f64, other as f64, 0);
                zones.push((one.min(other), one.max(other), steps));
                zones.drain(..zones.len().saturating_sub(MOST));
            }
            Call::Step(price, most_age) => {
                steps += 1;
                let is_old =
                    |added: usize| most_age.is_some_and(|most_age| steps - added > most_age);
                let holds = |&(low, high, added): &(i64, i64, usize)| {
                    !is_old(added) && (low..=high).contains(&price)
                };
                let wanted: Vec<bool> = zones.iter().map(holds).collect();
                zones.retain(|zone| !holds(zone) && !is_old(zone.2));
                let got = flagged.advance_flags(price as f64, most_age);
                let old = advanced.advance(price as f64, most_age);
                if got != wanted {
                    return Err(differs(number, wanted, got));
                }
                if old != wanted[..zones.len()] {
                    return Err(format!("call {number}: advance gives {old:?}"));
                }
            }
        }
        let states = [&flagged, &advanced].map(|state| format!("{state:?}"));
        if states[0] != states[1] || flagged.zone_count() != zones.len() {
            return Err(format!("call {number}: the states are {states:?}"));
        }
    }
    Ok(())
}

#[test]
fn taf08_r10_one_flag_for_each_zone() {
    let mut zones = ActiveZoneList::new(4).unwrap();
    zones.add(11.0, 10.0, 0);
    zones.add(21.0, 20.0, 0);
    assert_eq!(zones.advance_flags(20.5, None), [false, true], "TAF08-R10");
    rule(
        "TAF08-R10",
        |draw, _| {
            (0..draw.within(0, 20))
                .map(|_| {
                    let mut price = || draw.within(0, 12) as i64;
                    let (one, other) = (price(), price());
                    if draw.one_in(2) {
                        Call::Add(one, other)
                    } else {
                        Call::Step(one, draw.of(&[None, None, Some(0), Some(1), Some(3)]))
                    }
                })
                .collect()
        },
        |calls: &Vec<Call>| shorter(calls),
        |calls| flags_each_zone(calls),
    );
}

/// Open, high, low and close in whole ticks.
type Candle = [i64; 4];

#[derive(Debug, Clone)]
struct Gaps {
    most: usize,
    candles: Vec<Candle>,
}

/// The gap that a bar completes: its direction, bottom and top.
fn gap(candles: &[Candle], bar: usize) -> Option<(i64, i64, i64)> {
    let [first, middle, last] = candles.get(bar.checked_sub(2)?..=bar)? else {
        return None;
    };
    if first[1] < last[2] && middle[3] > middle[0] {
        Some((1, first[1], last[2]))
    } else if first[2] > last[1] && middle[3] < middle[0] {
        Some((-1, last[1], first[2]))
    } else {
        None
    }
}

/// R13: a gap is open until a later bar reaches it, or until `most` newer ones
/// were open beside it.
fn keeps_the_newest_gaps(case: &Gaps) -> Result<(), String> {
    // The class takes the first bar for two bars, and finds a gap on the second.
    // A first bar without a body hides that: only the limit is new.
    let first = case.candles.first().map(|candle| [candle[0]; 4]);
    let candles: Vec<Candle> = first
        .into_iter()
        .chain(case.candles.iter().copied())
        .collect();
    let mut limited = FairValueGap::with_max_zones(case.most).unwrap();
    let mut wide = FairValueGap::with_max_zones(candles.len() + 1).unwrap();
    let mut free = FairValueGap::new();
    let mut open: Vec<usize> = Vec::new();
    for (bar, candle) in candles.iter().enumerate() {
        let [start, high, low, end] = candle.map(|ticks| ticks as f64);
        let is_reached = |&from: &usize| match gap(&candles, from) {
            Some((1, _, top)) => candle[2] <= top,
            Some((_, bottom, _)) => candle[1] >= bottom,
            None => false,
        };
        let reached = open.iter().copied().rfind(is_reached);
        let mitigated = reached.and_then(|from| gap(&candles, from));
        open.retain(|from| !is_reached(from));
        let new = gap(&candles, bar);
        open.extend(new.map(|_| bar));
        open.drain(..open.len().saturating_sub(case.most));

        let or_nan = |value: Option<i64>| value.map_or(f64::NAN, |value| value as f64);
        let wanted = [
            or_nan(new.map(|gap| gap.0)),
            or_nan(new.map(|gap| gap.2)),
            or_nan(new.map(|gap| gap.1)),
            or_nan(mitigated.map(|gap| gap.0)),
        ];
        let texts = [&mut limited, &mut wide, &mut free]
            .map(|state| format!("{:?}", state.append(start, high, low, end).unwrap()));
        let text = format!(
            "FairValueGapValue {{ signal: {:?}, top: {:?}, bottom: {:?}, mitigated: {:?} }}",
            wanted[0], wanted[1], wanted[2], wanted[3]
        );
        if texts[0] != text {
            return Err(differs(bar, text, texts[0].clone()));
        }
        if texts[1] != texts[2] {
            return Err(format!("bar {bar}: a wide limit gives {}", texts[1]));
        }
        let held = format!("{limited:?}").matches("FvgZone {").count();
        if held != open.len() {
            return Err(format!("bar {bar}: {held} gaps, expected {}", open.len()));
        }
    }
    Ok(())
}

#[test]
fn taf08_r13_the_oldest_gap_gives_way() {
    assert!(FairValueGap::with_max_zones(0).is_err(), "TAF08-R13");
    rule(
        "TAF08-R13",
        |draw, _| {
            // A walk with a trend, so that gaps stay open.
            let trend = draw.within(0, 6) as i64 - 3;
            let count = draw.within(0, 40);
            let places = walk(draw, count, 4);
            let candles = places.into_iter().enumerate().map(|(bar, place)| {
                let start = place + trend * bar as i64;
                let end = start + 2 * trend + draw.within(0, 6) as i64 - 3;
                let (above, below) = (draw.within(0, 2) as i64, draw.within(0, 2) as i64);
                [start, start.max(end) + above, start.min(end) - below, end]
            });
            let candles = candles.collect();
            Gaps {
                most: draw.within(1, 4),
                candles,
            }
        },
        |case| {
            let with = |candles| Gaps {
                candles,
                ..case.clone()
            };
            shorter(&case.candles).into_iter().map(with).collect()
        },
        keeps_the_newest_gaps,
    );
}

#[derive(Debug, Clone)]
struct Swings {
    length: usize,
    /// High, low and close in whole ticks.
    bars: Vec<[i64; 3]>,
}

/// The swing that a bar confirms: its direction and level.
fn swing(case: &Swings, bar: usize) -> Option<(i64, i64)> {
    let start = bar.checked_sub(2 * case.length)?;
    let ([high, low, _], around) = (case.bars[start + case.length], &case.bars[start..=bar]);
    let is_high = around.iter().all(|other| other[0] <= high);
    let is_low = around.iter().all(|other| other[1] >= low);
    match (is_high, is_low) {
        (true, false) => Some((1, high)),
        (false, true) => Some((-1, low)),
        _ => None,
    }
}

/// The structure that a bar completes: its direction and the level to break.
fn structure(case: &Swings, bar: usize) -> Option<(i64, i64)> {
    swing(case, bar)?;
    let found: Vec<_> = (0..=bar).filter_map(|bar| swing(case, bar)).collect();
    let &[(first, a), (second, b), (third, c), (fourth, d)] = found.last_chunk()?;
    match (first, second, third, fourth) {
        (-1, 1, -1, 1) if a < c && b < d => Some((1, b)),
        (1, -1, 1, -1) if a > c && b > d => Some((-1, b)),
        _ => None,
    }
}

/// R14: a structure is made of swings only, and is broken by the first later close
/// beyond its level, unless a newer one is there before.
fn takes_only_swings(case: &Swings) -> Result<(), String> {
    let mut state = BreakOfStructureChangeOfCharacter::new(case.length)
        .unwrap()
        .with_structure_from(StructureFrom::Swings);
    let (mut waiting, mut trend) = (None, None);
    for (bar, &[high, low, close]) in case.bars.iter().enumerate() {
        let is_broken = |&(direction, level): &(i64, i64)| (close - level) * direction > 0;
        let broken = waiting.filter(is_broken);
        if let Some((direction, _)) = broken {
            (waiting, trend) = (None, Some(direction));
        }
        let new = structure(case, bar);
        waiting = new.or(waiting);
        let turned = new.filter(|new| trend.is_some_and(|trend| trend != new.0));

        let wanted = [
            new.map(|new| new.0),
            turned.map(|new| new.0),
            new.or(broken).map(|event| event.1),
            broken.map(|event| event.0),
        ];
        let value = state.append(high as f64, low as f64, close as f64);
        let got = [value.bos, value.choch, value.level, value.broken]
            .map(|number| (!number.is_nan()).then_some(number as i64));
        if got != wanted {
            return Err(differs(bar, wanted, got));
        }
    }
    Ok(())
}

#[test]
fn taf08_r14_a_structure_is_made_of_swings() {
    // Lows of 8 and 9 and highs of 12 and 14, two bars or more apart.
    let closes = [10, 9, 8, 10, 12, 11, 9, 11, 14, 13, 12, 15];
    let events = |structure_from| -> Vec<(usize, f64, f64)> {
        let mut state = BreakOfStructureChangeOfCharacter::new(2)
            .unwrap()
            .with_structure_from(structure_from);
        let values = closes
            .map(f64::from)
            .map(|price| state.append(price, price, price));
        let is_event = |(bar, value): (usize, _)| {
            let taflow::indicators::BreakOfStructureChangeOfCharacterValue { bos, level, .. } =
                value;
            (!f64::is_nan(bos)).then_some((bar, bos, level))
        };
        values
            .into_iter()
            .enumerate()
            .filter_map(is_event)
            .collect()
    };
    assert_eq!(
        events(StructureFrom::Swings),
        [(10, 1.0, 12.0)],
        "TAF08-R14"
    );
    assert_eq!(events(StructureFrom::Bars), [], "TAF08-R14: bars");
    rule(
        "TAF08-R14",
        |draw, _| {
            let count = draw.within(0, 60);
            let bars = walk(draw, count, 5).into_iter().map(|close| {
                let (above, below) = (draw.within(0, 2) as i64, draw.within(0, 2) as i64);
                [close + above, close - below, close]
            });
            let bars = bars.collect();
            Swings {
                length: draw.within(1, 3),
                bars,
            }
        },
        |case| {
            let with = |bars| Swings {
                bars,
                ..case.clone()
            };
            shorter(&case.bars).into_iter().map(with).collect()
        },
        takes_only_swings,
    );
}
