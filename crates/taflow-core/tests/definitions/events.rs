//! R10: a flag for each zone. R13: a limit on open gaps, and TAF15-R1: a gap needs
//! three bars. R14: a structure from swings.

use super::cases::{differs, shorter, walk};
use super::draw::{rule, Draw};
use taflow::indicators::{
    ActiveZoneList, BreakOfStructureChangeOfCharacter, FairValueGap, FairValueGapValue,
    StructureFrom,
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

impl Gaps {
    /// A walk with a trend, so that gaps stay open.
    fn draw(draw: &mut Draw) -> Self {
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
        Self {
            most: draw.within(1, 4),
            candles,
        }
    }

    fn smaller(&self) -> Vec<Self> {
        let with = |candles| Self {
            candles,
            ..self.clone()
        };
        shorter(&self.candles).into_iter().map(with).collect()
    }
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

/// The value of each bar and the number of gaps open after it: a gap is open until a
/// later bar reaches it, or until `most` newer ones were open beside it.
fn gaps_by_definition(candles: &[Candle], most: usize) -> Vec<(String, usize)> {
    let mut open: Vec<usize> = Vec::new();
    let row = |(bar, candle): (usize, &Candle)| {
        let is_reached = |&from: &usize| match gap(candles, from) {
            Some((1, _, top)) => candle[2] <= top,
            Some((_, bottom, _)) => candle[1] >= bottom,
            None => false,
        };
        let reached = open.iter().copied().rfind(is_reached);
        let mitigated = reached.and_then(|from| gap(candles, from));
        open.retain(|from| !is_reached(from));
        let new = gap(candles, bar);
        open.extend(new.map(|_| bar));
        open.drain(..open.len().saturating_sub(most));

        let or_nan = |value: Option<i64>| value.map_or(f64::NAN, |value| value as f64);
        let value = FairValueGapValue {
            signal: or_nan(new.map(|gap| gap.0)),
            top: or_nan(new.map(|gap| gap.2)),
            bottom: or_nan(new.map(|gap| gap.1)),
            mitigated: or_nan(mitigated.map(|gap| gap.0)),
        };
        (format!("{value:?}"), open.len())
    };
    candles.iter().enumerate().map(row).collect()
}

/// The same from the class, bar by bar.
fn gaps_of(state: &mut FairValueGap, candles: &[Candle]) -> Vec<(String, usize)> {
    let row = |candle: &Candle| {
        let [open, high, low, close] = candle.map(|ticks| ticks as f64);
        let value = state.append(open, high, low, close).unwrap();
        let held = format!("{state:?}").matches("FvgZone {").count();
        (format!("{value:?}"), held)
    };
    candles.iter().map(row).collect()
}

fn first_difference(
    kind: &str,
    wanted: &[(String, usize)],
    got: &[(String, usize)],
) -> Result<(), String> {
    match (0..wanted.len()).find(|&bar| wanted[bar] != got[bar]) {
        Some(bar) => Err(format!("{kind}, {}", differs(bar, &wanted[bar], &got[bar]))),
        None => Ok(()),
    }
}

/// R13: only the limit takes a gap away before a bar reaches it.
fn keeps_the_newest_gaps(case: &Gaps) -> Result<(), String> {
    let wide = case.candles.len() + 1;
    let new = |most| FairValueGap::with_max_zones(most).unwrap();
    let limited = gaps_of(&mut new(case.most), &case.candles);
    let wanted = gaps_by_definition(&case.candles, case.most);
    first_difference("limited", &wanted, &limited)?;
    let free = gaps_of(&mut FairValueGap::new(), &case.candles);
    first_difference("wide", &free, &gaps_of(&mut new(wide), &case.candles))
}

#[test]
fn taf08_r13_the_oldest_gap_gives_way() {
    assert!(FairValueGap::with_max_zones(0).is_err(), "TAF08-R13");
    rule(
        "TAF08-R13",
        |draw, _| Gaps::draw(draw),
        Gaps::smaller,
        keeps_the_newest_gaps,
    );
}

/// TAF15-R1: a new state, one after a reset and one after other bars and a reset.
fn needs_three_bars(case: &Gaps) -> Result<(), String> {
    let half = &case.candles[case.candles.len() / 2..];
    for most in [None, Some(case.most)] {
        let wanted = gaps_by_definition(&case.candles, most.unwrap_or(usize::MAX));
        let mut state = most.map_or_else(FairValueGap::new, |most| {
            FairValueGap::with_max_zones(most).unwrap()
        });
        for before in [&[], &case.candles[..], half] {
            gaps_of(&mut state, before);
            state.reset();
            if state.value().is_some() {
                return Err("a value after a reset".into());
            }
            let kind = format!("at most {most:?}, after {} bars", before.len());
            first_difference(&kind, &wanted, &gaps_of(&mut state, &case.candles))?;
        }
    }
    Ok(())
}

#[test]
fn taf15_r1_a_gap_needs_three_bars() {
    // The second bar opens above the high of the first. The third falls below the
    // place where a gap of these two would be.
    let candles = [[10, 11, 9, 11], [13, 15, 12, 14], [12, 13, 10, 11]];
    let mut state = FairValueGap::new();
    for [open, high, low, close] in candles.map(|candle| candle.map(f64::from)) {
        let value = state.append(open, high, low, close).unwrap();
        let numbers = [value.signal, value.top, value.bottom, value.mitigated];
        assert!(
            numbers.iter().all(|number| number.is_nan()),
            "TAF15-R1: {value:?}"
        );
    }
    rule(
        "TAF15-R1",
        |draw, _| Gaps::draw(draw),
        Gaps::smaller,
        needs_three_bars,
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

/// The structure at the end of some swings: the number of its last run, its
/// direction and the level to break.
///
/// Swings of one kind in a row are a run, and its strongest one is the point.
fn structure(swings: &[(i64, i64)]) -> Option<(usize, i64, i64)> {
    let runs: Vec<_> = swings.chunk_by(|one, next| one.0 == next.0).collect();
    let strongest = |run: &&[(i64, i64)]| {
        let levels = run.iter().map(|&(kind, level)| kind * level);
        run[0].0 * levels.max().unwrap()
    };
    let points: Vec<i64> = runs.iter().map(strongest).collect();
    let &[a, b, c, d] = points.last_chunk()?;
    let direction = runs.last()?[0].0;
    let goes_on = (c - a) * direction > 0 && (d - b) * direction > 0;
    goes_on.then_some((runs.len(), direction, b))
}

/// The structure that a bar completes, when no bar before has completed it.
fn new_structure(swings: &[Option<(i64, i64)>], bar: usize) -> Option<(i64, i64)> {
    swings[bar]?;
    let until = |bar: usize| {
        let found: Vec<_> = swings[..=bar].iter().copied().flatten().collect();
        structure(&found)
    };
    let (run, direction, level) = until(bar)?;
    let mut before = (0..bar).rev().filter_map(until);
    let is_old = before.any(|(earlier, ..)| earlier == run);
    (!is_old).then_some((direction, level))
}

/// R14: a structure is made of the strongest swing of each run, counts once, and is
/// broken by the first later close beyond its level, unless a newer one is there
/// before.
fn takes_alternating_swings(case: &Swings) -> Result<(), String> {
    let mut state = BreakOfStructureChangeOfCharacter::new(case.length)
        .unwrap()
        .with_structure_from(StructureFrom::Swings);
    let swings: Vec<_> = (0..case.bars.len()).map(|bar| swing(case, bar)).collect();
    let (mut waiting, mut trend) = (None, None);
    for (bar, &[high, low, close]) in case.bars.iter().enumerate() {
        let is_broken = |&(direction, level): &(i64, i64)| (close - level) * direction > 0;
        let broken = waiting.filter(is_broken);
        if let Some((direction, _)) = broken {
            (waiting, trend) = (None, Some(direction));
        }
        let new = new_structure(&swings, bar);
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
        takes_alternating_swings,
    );
}

/// One point for each run of swings, one event for each structure.
#[test]
fn taf08_r14_a_run_of_swings_is_one_point() {
    // Highs of 120 and `second` without a low between them, a higher low, and highs
    // of 140 and 150: the second of these completes the structure of the first again.
    for (second, level) in [(130, 130.0), (120, 120.0), (115, 120.0)] {
        // High, low and close.
        let bars = [
            [100, 90, 95],
            [95, 70, 80],
            [110, 80, 90],
            [120, 85, 90],
            [110, 86, 90],
            [second, 87, 90],
            [112, 80, 90],
            [111, 75, 90],
            [120, 85, 90],
            [140, 88, 90],
            [125, 89, 90],
            [150, 90, 145],
            [130, 89, 100],
            [131, 88, 131],
        ];
        let mut state = BreakOfStructureChangeOfCharacter::new(1)
            .unwrap()
            .with_structure_from(StructureFrom::Swings);
        let mut events = Vec::new();
        for (bar, prices) in bars.into_iter().enumerate() {
            let [high, low, close] = prices.map(f64::from);
            let value = state.append(high, low, close);
            if !value.bos.is_nan() {
                events.push((bar, "structure", value.level));
            }
            if !value.broken.is_nan() {
                events.push((bar, "broken", value.level));
            }
        }
        // The close of 131 is above the level too, but that one is broken already.
        assert_eq!(
            events,
            [(10, "structure", level), (11, "broken", level)],
            "TAF08-R14: a second high of {second}"
        );
    }
}
