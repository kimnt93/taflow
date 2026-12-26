//! R4: a constructor returns or refuses; it never panics or aborts.

use taflow::indicators::*;
use taflow::stream::Window;
use taflow::{MaType, TaError, TaResult};

use super::constructors::{constructors, Argument, Constructor, Kind};
use super::draw::{rule, Draw};
use super::source;

/// The largest window: 2^24 bars.
const LARGEST: usize = 16_777_216;

#[derive(Clone)]
struct Case<'a> {
    constructor: &'a Constructor,
    arguments: Vec<Argument>,
}

impl std::fmt::Debug for Case<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}(", self.constructor.name)?;
        for (parameter, argument) in self.constructor.parameters.iter().zip(&self.arguments) {
            write!(f, " {}: {argument:?}", parameter.name)?;
        }
        write!(f, " )")
    }
}

/// Whether R4 names the argument as one that a constructor refuses.
fn refused(kind: Kind, argument: Argument) -> bool {
    match argument {
        Argument::Size(size) => size > LARGEST,
        Argument::Whole(_) => false,
        Argument::Float(value) if value.is_nan() => true,
        Argument::Float(value) if value.is_infinite() => match kind {
            Kind::FloatOrInfinities => false,
            Kind::FloatOrInfinity => value < 0.0,
            _ => true,
        },
        Argument::Float(_) => false,
    }
}

fn keeps(case: &Case) -> Result<(), String> {
    let answer = (case.constructor.make)(&case.arguments);
    let mut pairs = case.constructor.parameters.iter().zip(&case.arguments);
    let bad = pairs.find(|(parameter, &argument)| refused(parameter.kind, argument));
    match (bad, answer) {
        (Some((parameter, _)), Ok(())) => Err(format!("{} is accepted", parameter.name)),
        (_, Err(error)) if !matches!(error, TaError::InvalidParameter { .. }) => {
            Err(format!("the error is {error:?}"))
        }
        _ => Ok(()),
    }
}

/// Cases with one more argument at its usual value.
fn smaller<'a>(case: &Case<'a>) -> Vec<Case<'a>> {
    let usual = case.constructor.usual();
    (0..usual.len())
        .filter(|&place| case.arguments[place] != usual[place])
        .map(|place| {
            let mut less = case.clone();
            less.arguments[place] = usual[place];
            less
        })
        .collect()
}

/// Sizes that are small or refused: a state near the limit would need much memory.
fn draw_size(draw: &mut Draw) -> usize {
    let largest = [
        LARGEST + 1,
        2 * LARGEST,
        1 << 32,
        1 << 62,
        usize::MAX / 2,
        usize::MAX / 2 + 1,
        usize::MAX - 1,
        usize::MAX,
    ];
    match draw.within(0, 2) {
        0 => draw.within(0, 4),
        1 => draw.within(0, 300),
        _ => draw.of(&largest),
    }
}

fn draw_float(draw: &mut Draw, class: &str) -> f64 {
    let any = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        2.0,
    ];
    // FracDiff sums weights until they are small; the limit on their number has
    // tests of its own, with a smaller limit.
    let extreme = [
        f64::MIN_POSITIVE,
        5e-324,
        f64::MAX,
        f64::MIN,
        1e300,
        -1e300,
        1e9,
    ];
    if class != "FracDiff::new" && draw.one_in(3) {
        draw.of(&extreme)
    } else {
        draw.of(&any)
    }
}

#[test]
fn taf06_r4_drawn_parameters() {
    let constructors = constructors();
    let draw_case = |draw: &mut Draw, number: usize| {
        let constructor = &constructors[number % constructors.len()];
        let mut arguments = constructor.usual();
        for argument in &mut arguments {
            if draw.one_in(3) {
                continue;
            }
            *argument = match argument {
                Argument::Size(_) => Argument::Size(draw_size(draw)),
                Argument::Float(_) => Argument::Float(draw_float(draw, constructor.name)),
                Argument::Whole(_) => {
                    Argument::Whole(draw.of(&[0, 1, 5, 7, 8, 9, -1, i32::MIN, i32::MAX]))
                }
            };
        }
        Case {
            constructor,
            arguments,
        }
    };
    rule("TAF06-R4", draw_case, smaller, keeps);
}

/// Calls the constructor with `argument` in `place` and usual values beside it.
fn make(constructor: &Constructor, place: usize, argument: Argument) -> TaResult<()> {
    let mut arguments = constructor.usual();
    arguments[place] = argument;
    (constructor.make)(&arguments)
}

fn assert_refused(what: &str, answer: TaResult<()>, name: &str, value: &str) {
    match answer {
        Err(TaError::InvalidParameter {
            name: got_name,
            value: got_value,
            ..
        }) => assert_eq!((got_name, &*got_value), (name, value), "TAF06-R4: {what}"),
        other => panic!("TAF06-R4: {what} = {value} gives {other:?}"),
    }
}

#[test]
fn taf06_r4_nan_and_infinities() {
    for constructor in constructors() {
        for (place, parameter) in constructor.parameters.iter().enumerate() {
            if !matches!(parameter.usual, Argument::Float(_)) {
                continue;
            }
            for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                let what = format!("{} {} = {value}", constructor.name, parameter.name);
                let answer = make(&constructor, place, Argument::Float(value));
                if refused(parameter.kind, Argument::Float(value)) {
                    let error = answer.expect_err(&format!("TAF06-R4: {what}"));
                    assert!(
                        matches!(error, TaError::InvalidParameter { .. }),
                        "TAF06-R4: {what} gives {error:?}"
                    );
                } else {
                    answer.unwrap_or_else(|error| panic!("TAF06-R4: {what} gives {error}"));
                }
            }
        }
    }
}

/// A size whose largest accepted value depends on another parameter.
struct Related {
    constructor: &'static str,
    parameter: &'static str,
    /// The parameter that must be as large, or larger.
    larger: Option<&'static str>,
    largest: usize,
    /// False when a state with `largest` needs about 1 GB: `input_contract_test.rs`
    /// tests that limit on the check itself.
    built: bool,
}

const fn related(
    constructor: &'static str,
    parameter: &'static str,
    larger: Option<&'static str>,
    largest: usize,
    built: bool,
) -> Related {
    Related {
        constructor,
        parameter,
        larger,
        largest,
        built,
    }
}

const RELATED: [Related; 14] = [
    related(
        "AwesomeOscillator::new",
        "fast",
        Some("slow"),
        LARGEST,
        true,
    ),
    related(
        "DecyclerOscillator::new",
        "fast",
        Some("slow"),
        LARGEST - 1,
        true,
    ),
    related(
        "Hurst::new",
        "chunks",
        Some("timeperiod"),
        LARGEST / 2,
        true,
    ),
    related(
        "KlingerVolumeOscillator::new",
        "fast",
        Some("slow"),
        LARGEST - 1,
        true,
    ),
    related(
        "RollingCointegration::new",
        "augmented_dickey_fuller_lags",
        Some("period"),
        11_584,
        false,
    ),
    related(
        "RollingGrangerCausality::new",
        "lag",
        Some("period"),
        5_792,
        false,
    ),
    related(
        "RollingLeadLagCrossCorrelation::new",
        "window",
        None,
        LARGEST - 2 * 10,
        true,
    ),
    related(
        "RollingLeadLagCrossCorrelation::new",
        "max_lag",
        None,
        (LARGEST - 20) / 2,
        true,
    ),
    related(
        "RollingMaximumDrawdown::new",
        "timeperiod",
        None,
        LARGEST,
        false,
    ),
    related(
        "RoofingFilter::new",
        "low_period",
        Some("high_period"),
        LARGEST - 1,
        true,
    ),
    related(
        "VariablePeriodMovingAverage::new",
        "min_period",
        Some("max_period"),
        LARGEST,
        true,
    ),
    related(
        "VariablePeriodMovingAverage::new",
        "max_period",
        None,
        16_383,
        false,
    ),
    related(
        "VolumeOscillator::new",
        "fast",
        Some("slow"),
        LARGEST - 1,
        true,
    ),
    related(
        "VolumeWeightedMovingAverageConvergenceDivergence::new",
        "fast",
        Some("slow"),
        LARGEST - 1,
        true,
    ),
];

#[test]
fn taf06_r4_every_size_has_the_limit() {
    let mut seen = 0;
    for constructor in constructors() {
        for (place, parameter) in constructor.parameters.iter().enumerate() {
            if parameter.kind != Kind::Size {
                continue;
            }
            let what = format!("{} {}", constructor.name, parameter.name);
            let is_this = |related: &&Related| {
                [related.constructor, related.parameter] == [constructor.name, parameter.name]
            };
            let related = RELATED.iter().find(is_this);
            seen += usize::from(related.is_some());
            let make = |size: usize, larger: usize| {
                let mut arguments = constructor.usual();
                arguments[place] = Argument::Size(size);
                if let Some(name) = related.and_then(|related| related.larger) {
                    let place = constructor.parameters.iter().position(|p| p.name == name);
                    arguments[place.unwrap()] = Argument::Size(larger);
                }
                (constructor.make)(&arguments)
            };
            let over = LARGEST + 1;
            assert_refused(
                &what,
                make(over, usize::MAX),
                parameter.name,
                &over.to_string(),
            );
            let answer = make(usize::MAX, usize::MAX);
            assert!(answer.is_err(), "TAF06-R4: {what} = usize::MAX is accepted");
            let largest = related.map_or(LARGEST, |related| related.largest);
            assert!(
                make(largest + 1, LARGEST).is_err(),
                "TAF06-R4: {what} = {} is accepted",
                largest + 1
            );
            if related.is_none_or(|related| related.built) {
                make(largest, LARGEST).unwrap_or_else(|error| {
                    panic!("TAF06-R4: {what} = {largest}, the limit, gives {error}")
                });
            }
        }
    }
    assert_eq!(seen, RELATED.len(), "each exception names a parameter");
}

#[test]
fn a_moving_average_with_6000_periods_is_accepted() {
    VariablePeriodMovingAverage::new(1, 6_000, MaType::SimpleMovingAverage).unwrap();
}

#[test]
fn taf06_r4_the_window_has_the_limit() {
    Window::new(LARGEST).expect("TAF06-R4: the largest window");
    for size in [LARGEST + 1, usize::MAX] {
        assert_refused(
            "Window::new",
            Window::new(size).map(drop),
            "capacity",
            &size.to_string(),
        );
    }
}

/// The answers on small sizes and plain floats are those of version 0.1.2.
///
/// `refusals.txt` holds what 0.1.2 refused, and what the constructors refuse that
/// came after it. FracDiff with an infinite `d` is not in it, because 0.1.2 did not
/// return from that call.
#[test]
fn the_earlier_refusals_keep_their_text() {
    assert_eq!(refusals(), include_str!("refusals.txt"));
}

fn refusals() -> String {
    let mut lines = String::new();
    for constructor in constructors() {
        for (place, parameter) in constructor.parameters.iter().enumerate() {
            let arguments: Vec<Argument> = match parameter.usual {
                Argument::Size(_) => (0..6).map(Argument::Size).collect(),
                Argument::Float(_) => [-1.0, -0.0, 0.0, 0.5, 1.0, 2.0]
                    .map(Argument::Float)
                    .to_vec(),
                Argument::Whole(_) => [-1, 0, 9].map(Argument::Whole).to_vec(),
            };
            for argument in arguments {
                if let Err(error) = make(&constructor, place, argument) {
                    let class = constructor.name.split("::").next().unwrap();
                    lines += &format!("{class} {} {argument:?}: {error}\n", parameter.name);
                }
            }
        }
    }
    lines
}

/// The constructors that return the state itself. `try_new` beside them refuses.
const WITHOUT_REFUSAL: [&str; 4] = [
    "OpeningRange::new",
    "ParabolicSar::new",
    "ParabolicSarExtended::new",
    "SignedPower::new",
];

#[test]
fn every_constructor_with_parameters_is_in_the_table() {
    let kind = |declared: &str| match declared {
        "usize" => "Size",
        "f64" => "Float",
        "i32" => "Minutes",
        "MaType" => "Average",
        other => panic!("a parameter of a new type: {other}"),
    };
    let mut declared: Vec<String> = source::functions()
        .iter()
        .filter(|function| !function.takes_self())
        .filter(|function| !WITHOUT_REFUSAL.contains(&function.name.as_str()))
        .map(|function| {
            let kinds: Vec<_> = function.parameters.iter().map(|(_, k)| kind(k)).collect();
            format!("{} {kinds:?}", function.name)
        })
        .collect();
    let mut listed: Vec<String> = constructors()
        .iter()
        .map(|constructor| {
            let kinds: Vec<_> = constructor
                .parameters
                .iter()
                .map(|parameter| match parameter.kind {
                    Kind::Size => "Size",
                    Kind::Minutes => "Minutes",
                    Kind::Average => "Average",
                    _ => "Float",
                })
                .collect();
            format!("{} {kinds:?}", constructor.name)
        })
        .collect();
    declared.sort();
    listed.sort();
    assert_eq!(declared, listed);
}

/// The constructors of 0.1 make the same state as those that can refuse.
#[test]
#[allow(deprecated)]
fn the_earlier_constructors_keep_their_result() {
    let bars: Vec<[f64; 2]> = (0..60)
        .map(|bar| {
            let middle = 100.0 + 9.0 * f64::from(bar * bar % 17);
            [middle + 1.0, middle - 1.0]
        })
        .collect();
    let sar = |mut state: ParabolicSar| bars.iter().map(|b| state.append(b[0], b[1])).collect();
    let old: Vec<_> = sar(ParabolicSar::new(0.03, 0.3));
    assert_eq!(old, sar(ParabolicSar::try_new(0.03, 0.3).unwrap()));

    let extended =
        |mut state: ParabolicSarExtended| bars.iter().map(|b| state.append(b[0], b[1])).collect();
    let old: Vec<_> = extended(ParabolicSarExtended::new(
        0.0, 0.1, 0.02, 0.02, 0.2, 0.03, 0.03, 0.3,
    ));
    let new = ParabolicSarExtended::try_new(0.0, 0.1, 0.02, 0.02, 0.2, 0.03, 0.03, 0.3);
    assert_eq!(old, extended(new.unwrap()));

    let range = |mut state: OpeningRange| {
        let answers: Vec<_> = (0..60)
            .map(|bar| {
                let [high, low] = bars[bar];
                format!("{:?}", state.append(high, low, high, bar % 20 == 0))
            })
            .collect();
        answers
    };
    let old = range(OpeningRange::new(5));
    assert_eq!(old, range(OpeningRange::try_new(5).unwrap()));

    assert!(SignedPower::try_new(f64::NAN).is_err());
    let _accepted: SignedPower = SignedPower::new(f64::NAN);
}
