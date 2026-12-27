//! R16 and TAF17-R7: the new definitions, and the classes that TAF-17 repairs, in one slice, in chunks, bar by bar and after a reset.

use super::cases::{shorter, walk};
use super::draw::rule;
use taflow::indicators::*;

/// The bits of the outputs of one bar; every NaN is the same one.
type Row = Vec<u64>;
/// Open, high, low, close and volume.
type Bar = [f64; 5];

fn row<const N: usize>(values: [f64; N]) -> Row {
    values
        .map(|value| if value.is_nan() { f64::NAN } else { value }.to_bits())
        .to_vec()
}

trait Subject {
    fn append(&mut self, bar: Bar) -> Row;
    /// The value, or the NaN that the history has where there is none.
    fn value(&self) -> Row;
    fn reset(&mut self);
}

macro_rules! subject {
    ($class:ident, |$state:ident, $bar:ident| $append:expr, [$($output:ident),+]) => {
        impl Subject for $class {
            fn append(&mut self, $bar: Bar) -> Row {
                let $state = self;
                let value = $append;
                row([$(value.$output),+])
            }
            fn value(&self) -> Row {
                match $class::value(self) {
                    Some(value) => row([$(value.$output),+]),
                    None => row([$({
                        stringify!($output);
                        f64::NAN
                    }),+]),
                }
            }
            fn reset(&mut self) {
                $class::reset(self);
            }
        }
    };
}

macro_rules! ratio {
    ($class:ident, |$state:ident, $bar:ident| $append:expr) => {
        impl Subject for $class {
            fn append(&mut self, $bar: Bar) -> Row {
                let $state = self;
                row([$append.unwrap_or(f64::NAN)])
            }
            fn value(&self) -> Row {
                row([$class::value(self).unwrap_or(f64::NAN)])
            }
            fn reset(&mut self) {
                $class::reset(self);
            }
        }
    };
}

ratio!(BarsSince, |state, bar| state.append(bar[3] > bar[0] + 1.0));
ratio!(RollingCalmar, |state, bar| state.append(bar[3]));
ratio!(RollingRecoveryFactor, |state, bar| state.append(bar[3]));
ratio!(RollingVarianceRatio, |state, bar| state
    .append(bar[3], bar[0]));
ratio!(ProjectionBands, |state, bar| state.append(bar[3]));
ratio!(FractalDimension, |state, bar| state.append(bar[3]));
ratio!(HighestSince, |state, bar| state
    .append(bar[3] > bar[0] + 1.0, bar[1]));
ratio!(LowestSince, |state, bar| state
    .append(bar[3] > bar[0] + 1.0, bar[2]));
ratio!(RollSpread, |state, bar| state.append(bar[3]));
ratio!(HedgeRatio, |state, bar| state.append(bar[3], bar[4]));
ratio!(SpreadZScore, |state, bar| state.append(bar[3], bar[4]));
ratio!(RollingCoefficientOfDetermination, |state, bar| state
    .append(bar[3], bar[4]));
ratio!(OrnsteinUhlenbeckHalfLife, |state, bar| state.append(bar[4]));
ratio!(GarmanKlassYangZhang, |state, bar| state
    .append(bar[0], bar[1], bar[2], bar[3]));
subject!(
    OrderBlock,
    |state, bar| state.append(bar[1], bar[2], bar[3], bar[4]),
    [ob, top, bottom, ob_volume, mitigated]
);
subject!(
    FairValueGap,
    |state, bar| state.append(bar[0], bar[1], bar[2], bar[3]).unwrap(),
    [signal, top, bottom, mitigated]
);
subject!(
    BreakOfStructureChangeOfCharacter,
    |state, bar| state.append(bar[1], bar[2], bar[3]),
    [bos, choch, level, broken]
);
subject!(
    SessionVolumeLevels,
    |state, bar| state.append(bar[1], bar[2], bar[3], bar[4], bar[0] > bar[3] + 3.0),
    [point_of_control, value_area_high, value_area_low]
);

type Make = fn(usize, usize) -> Box<dyn Subject>;

/// Each new definition, made from two small numbers.
const SUBJECTS: [Make; 7] = [
    |_, _| Box::new(BarsSince::new().with_before_first(BeforeFirst::Nan)),
    |a, _| {
        let state = RollingCalmar::new(a).unwrap();
        Box::new(state.with_basis(EquityBasis::Fraction))
    },
    |a, _| {
        let state = RollingRecoveryFactor::new(a).unwrap();
        Box::new(state.with_basis(EquityBasis::Fraction))
    },
    |a, b| {
        let state = RollingVarianceRatio::new(a + b + 4, b + 1).unwrap();
        Box::new(state.with_ratio_of(VarianceRatioOf::Horizons).unwrap())
    },
    |a, _| Box::new(FairValueGap::with_max_zones(a).unwrap()),
    |a, _| {
        let state = BreakOfStructureChangeOfCharacter::new(a.min(3)).unwrap();
        Box::new(state.with_structure_from(StructureFrom::Swings))
    },
    |a, b| Box::new(SessionVolumeLevels::with_bin_size(a as f64 / 10.0, b as f64 / 5.0).unwrap()),
];

/// The classes of TAF-17: the new definitions, then the repaired ones.
const PUBLISHED: [Make; 11] = [
    |a, _| {
        let state = ProjectionBands::new(a).unwrap();
        Box::new(state.with_center(ProjectionCenter::Bands))
    },
    |a, b| {
        let state = OrderBlock::new(a, b.min(2), b, 2.0).unwrap();
        Box::new(state.with_extent(OrderBlockExtent::Candle))
    },
    |a, _| {
        let state = FractalDimension::new(a + 3).unwrap();
        Box::new(state.with_rescaled_range_of(RescaledRangeOf::Returns))
    },
    |_, _| Box::new(HighestSince::new().with_before_first(ExtremeBeforeFirst::Nan)),
    |_, _| Box::new(LowestSince::new().with_before_first(ExtremeBeforeFirst::Nan)),
    |a, _| Box::new(RollSpread::new(a).unwrap()),
    |a, _| Box::new(HedgeRatio::new(a).unwrap()),
    |a, _| Box::new(SpreadZScore::new(a).unwrap()),
    |a, _| Box::new(RollingCoefficientOfDetermination::new(a).unwrap()),
    |a, _| Box::new(OrnsteinUhlenbeckHalfLife::new(a).unwrap()),
    |a, _| Box::new(GarmanKlassYangZhang::new(a).unwrap()),
];

#[derive(Debug, Clone)]
struct Case {
    subject: usize,
    sizes: [usize; 2],
    /// Bars of each chunk; what is left is the last one.
    chunks: Vec<usize>,
    bars: Vec<Bar>,
}

/// Appends every bar; the value is the row of the bar.
fn append_all(state: &mut dyn Subject, bars: &[Bar]) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for (number, &bar) in bars.iter().enumerate() {
        rows.push(state.append(bar));
        if state.value() != rows[number] {
            return Err(format!("bar {number}: the value is not the last row"));
        }
    }
    Ok(rows)
}

/// The levels take slices too; those of `BarsSince` are tested in `main.rs`.
fn slices_are_the_same(case: &Case, wanted: &[Row]) -> Result<(), String> {
    let [a, b] = case.sizes;
    let mut state = SessionVolumeLevels::with_bin_size(a as f64 / 10.0, b as f64 / 5.0).unwrap();
    for round in ["new", "reset"] {
        let (mut poc, mut high, mut low) = (Vec::new(), Vec::new(), Vec::new());
        let mut start = 0_usize;
        for size in case.chunks.iter().copied().chain([usize::MAX]) {
            let end = case.bars.len().min(start.saturating_add(size));
            let part = &case.bars[start..end];
            let column = |place: usize| part.iter().map(|bar| bar[place]).collect::<Vec<_>>();
            let anchors: Vec<bool> = part.iter().map(|bar| bar[0] > bar[3] + 3.0).collect();
            state
                .extend_slice_into(
                    &column(1),
                    &column(2),
                    &column(3),
                    &column(4),
                    &anchors,
                    &mut poc,
                    &mut high,
                    &mut low,
                )
                .unwrap();
            start = end;
        }
        let rows: Vec<Row> = (0..poc.len())
            .map(|bar| row([poc[bar], high[bar], low[bar]]))
            .collect();
        if rows != wanted {
            return Err(format!("chunks of a {round} state give {rows:?}"));
        }
        SessionVolumeLevels::reset(&mut state);
    }
    Ok(())
}

/// The rows of a new state, when every other way gives them too.
fn is_the_same_on_every_way(subjects: &[Make], case: &Case) -> Result<Vec<Row>, String> {
    let [a, b] = case.sizes;
    let new = || subjects[case.subject](a, b);
    let mut state = new();
    let wanted = append_all(&mut *state, &case.bars)?;
    state.reset();
    if state.value() != new().value() {
        return Err("a value after a reset".into());
    }
    if append_all(&mut *state, &case.bars)? != wanted {
        return Err("another history after a reset".into());
    }
    // A reset in the middle leaves nothing of the bars before it.
    let half = case.bars.len() / 2;
    let mut state = new();
    append_all(&mut *state, &case.bars[half..])?;
    state.reset();
    if append_all(&mut *state, &case.bars)? != wanted {
        return Err("another history after other bars and a reset".into());
    }
    Ok(wanted)
}

#[test]
fn taf08_r16_every_way_gives_the_same_bits() {
    every_way("TAF08-R16", &SUBJECTS, |case| {
        let rows = is_the_same_on_every_way(&SUBJECTS, case)?;
        if case.subject == SUBJECTS.len() - 1 {
            slices_are_the_same(case, &rows)?;
        }
        Ok(())
    });
}

#[test]
fn taf17_r7_every_way_gives_the_same_bits() {
    every_way("TAF17-R7", &PUBLISHED, |case| {
        is_the_same_on_every_way(&PUBLISHED, case).map(|_| ())
    });
}

fn every_way(id: &str, subjects: &[Make], keeps: impl Fn(&Case) -> Result<(), String>) {
    rule(
        id,
        |draw, number| {
            let count = draw.within(0, 50);
            let mut bars: Vec<Bar> = walk(draw, count, 5)
                .into_iter()
                .map(|ticks| {
                    let close = (ticks + 100) as f64 / 10.0;
                    let start = close + (draw.within(0, 80) as f64 - 40.0) / 10.0;
                    let reach = draw.within(0, 5) as f64 / 10.0;
                    let (high, low) = (start.max(close) + reach, start.min(close) - reach);
                    [start, high, low, close, draw.within(0, 9) as f64]
                })
                .collect();
            for bar in &mut bars {
                if draw.one_in(20) {
                    let place = draw.within(0, 4);
                    bar[place] = draw.of(&[f64::NAN, f64::INFINITY, -0.0, 1e18]);
                }
            }
            Case {
                subject: number % subjects.len(),
                sizes: [draw.within(1, 6), draw.within(1, 5)],
                chunks: (0..draw.within(0, 5)).map(|_| draw.within(0, 20)).collect(),
                bars,
            }
        },
        |case| {
            let with_bars = |bars| Case {
                bars,
                ..case.clone()
            };
            let with_chunks = |chunks| Case {
                chunks,
                ..case.clone()
            };
            let less_bars = shorter(&case.bars).into_iter().map(with_bars);
            less_bars
                .chain(shorter(&case.chunks).into_iter().map(with_chunks))
                .collect()
        },
        keeps,
    );
}
