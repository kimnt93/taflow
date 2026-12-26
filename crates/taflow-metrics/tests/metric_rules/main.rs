//! The rules for a metric that refuses an input, and for equity against the
//! returns of that equity, on the real code.
//!
//! `logic.json` holds the rules. A failure starts with the ID of its rule.

mod cases;
mod subjects;
mod user_metrics;

use cases::{draw_calls, draw_case, draw_members, every, simpler, Call, Case, Draw};
use subjects::{
    classes, equity_classes, pipeline, Class, Input, Members, Series, Subject, PIPELINE_METRICS,
};
use taflow_metrics::{MetricResult, NanPolicy};

const PIPELINE_INPUTS: &[Input] = &[
    Input::Returns,
    Input::LogReturns,
    Input::Equity,
    Input::Pnl([100.0, 50.0]),
];

fn feed(subject: &mut dyn Subject, call: &Call) -> MetricResult<()> {
    match call {
        Call::Select(input, _) => subject.select(*input, &call.series()),
        Call::Append(row) => subject.append(*row),
        Call::Extend(_) | Call::Uneven(_) => subject.extend(&call.series()),
        Call::Reset => {
            subject.reset();
            Ok(())
        }
    }
}

/// Plays the calls. The twin gets only those that are accepted, so it never saw
/// a refused one, and both must look the same after every call.
fn is_its_twin(make: impl Fn() -> Box<dyn Subject>, calls: &[Call]) -> Result<(), String> {
    let (mut subject, mut twin) = (make(), make());
    for (number, call) in calls.iter().enumerate() {
        let fed = feed(&mut *subject, call);
        if fed.is_ok() {
            feed(&mut *twin, call).map_err(|error| format!("the twin refused: {error}"))?;
        }
        let (got, wanted) = (subject.look(), twin.look());
        if got != wanted {
            return Err(format!(
                "after call {number}, {fed:?}: expected {wanted}, got {got}"
            ));
        }
    }
    Ok(())
}

fn show(case: &Case) -> String {
    format!("{}, {:?}, {:?}", case.class.name, case.policy, case.calls)
}

fn simpler_case(case: &Case) -> Vec<Case> {
    simpler(&case.calls)
        .into_iter()
        .map(|calls| Case {
            calls,
            ..case.clone()
        })
        .collect()
}

fn every_metric(id: &str, check: impl Fn(&Case) -> Result<(), String>) {
    let classes = classes();
    let make = |draw: &mut Draw, number: usize| draw_case(draw, classes[number % classes.len()]);
    every(id, make, simpler_case, show, check);
}

type PipelineCase = (Members, Vec<Call>);

fn every_pipeline(id: &str, check: impl Fn(&PipelineCase) -> Result<(), String>) {
    let make = |draw: &mut Draw, _| {
        let mut members = draw_members(draw, PIPELINE_INPUTS);
        // Two metrics of a user have a test of their own.
        let mut seen = false;
        members
            .retain(|(place, ..)| *place < PIPELINE_METRICS || !std::mem::replace(&mut seen, true));
        (members, draw_calls(draw, PIPELINE_INPUTS, false))
    };
    let simpler = |(members, calls): &PipelineCase| {
        let mut found: Vec<_> = simpler(calls)
            .into_iter()
            .map(|calls| (members.clone(), calls))
            .collect();
        for place in 0..members.len() {
            let mut less = members.clone();
            less.remove(place);
            found.push((less, calls.clone()));
        }
        found
    };
    every(id, make, simpler, |case| format!("{case:?}"), check);
}

#[test]
fn taf09_r1_a_metric_takes_an_input_whole_or_not_at_all() {
    every_metric("TAF09-R1", |case| {
        is_its_twin(|| (case.class.make)(case.policy), &case.calls)
    });
}

#[test]
fn taf09_r2_a_pipeline_takes_an_input_whole_or_not_at_all() {
    every_pipeline("TAF09-R2", |(members, calls)| {
        is_its_twin(|| Box::new(pipeline(members)), calls)
    });
}

/// Each input with a missing value is refused, not taken without it.
fn refuses_what_is_missing(
    make: impl Fn() -> Box<dyn Subject>,
    calls: &[Call],
) -> Result<(), String> {
    let mut subject = make();
    for (number, call) in calls.iter().enumerate() {
        let is_missing = match call {
            Call::Select(_, rows) | Call::Extend(rows) => rows.iter().any(|row| row[0].is_nan()),
            _ => false,
        };
        if feed(&mut *subject, call).is_ok() && is_missing {
            return Err(format!("call {number} with a missing value was taken"));
        }
    }
    Ok(())
}

#[test]
fn taf09_r3_a_missing_value_with_raise_changes_nothing() {
    let missing = |calls: &[Call]| {
        let mut calls = calls.to_vec();
        for call in &mut calls {
            if let Call::Select(_, rows) | Call::Extend(rows) = call {
                rows.iter_mut()
                    .skip(1)
                    .step_by(3)
                    .for_each(|row| row[0] = f64::NAN);
            }
        }
        calls
    };
    every_metric("TAF09-R3", |case| {
        let make = || (case.class.make)(NanPolicy::Raise);
        let calls = missing(&case.calls);
        is_its_twin(make, &calls).and_then(|()| refuses_what_is_missing(make, &calls))
    });
    every_pipeline("TAF09-R3", |(members, calls)| {
        // The last one forbids what the others may omit.
        let mut members = members.clone();
        members.push((0, NanPolicy::Raise, None));
        let make = || Box::new(pipeline(&members)) as Box<dyn Subject>;
        let calls = missing(calls);
        is_its_twin(make, &calls).and_then(|()| refuses_what_is_missing(make, &calls))
    });
}

/// Refuses a first input of one domain, then takes another as a new one does.
fn takes_another_domain(
    make: impl Fn() -> Box<dyn Subject>,
    inputs: &[Input],
    calls: &[Call],
) -> Result<(), String> {
    for call in calls {
        let mut subject = make();
        let Call::Select(refused, _) = call else {
            continue;
        };
        let Err(error) = feed(&mut *subject, call) else {
            continue;
        };
        for &input in inputs {
            let mut new = make();
            let none = Series::default();
            // One that was fed before it was added has its domain.
            let (got, wanted) = (subject.select(input, &none), new.select(input, &none));
            if got != wanted || subject.look() != new.look() {
                return Err(format!(
                    "{refused:?} was refused ({error}), then {input:?} gives {got:?}, \
                     and a new one {wanted:?}"
                ));
            }
            subject = make();
            let _ = feed(&mut *subject, call);
        }
    }
    Ok(())
}

#[test]
fn taf09_r4_a_refused_first_input_leaves_the_domain_open() {
    every_metric("TAF09-R4", |case| {
        let make = || (case.class.make)(case.policy);
        takes_another_domain(make, case.class.inputs, &case.calls)
    });
    every_pipeline("TAF09-R4", |(members, calls)| {
        takes_another_domain(|| Box::new(pipeline(members)), PIPELINE_INPUTS, calls)
    });
}

/// The error of the first value that is refused when they come one by one.
fn first_error(subject: &mut dyn Subject, call: &Call) -> MetricResult<()> {
    let series = call.series();
    if let Call::Select(input, _) = call {
        subject.select(*input, &Series::default())?;
    }
    (0..series.0.len()).try_for_each(|row| subject.append([series.0[row], series.1[row]]))
}

#[test]
fn taf09_r5_the_error_is_that_of_the_first_bad_value() {
    let compare = |call: &Call, got: MetricResult<()>, wanted: MetricResult<()>| {
        let (got, wanted) = (format!("{got:?}"), format!("{wanted:?}"));
        if got == wanted {
            return Ok(());
        }
        Err(format!("{call:?}: expected {wanted}, got {got}"))
    };
    let is_whole = |call: &Call| {
        let of_a_matrix = matches!(call, Call::Select(Input::Matrix, _));
        matches!(call, Call::Select(..) | Call::Extend(_)) && !of_a_matrix
    };
    every_metric("TAF09-R5", |case| {
        let (mut subject, mut single) = (
            (case.class.make)(case.policy),
            (case.class.make)(case.policy),
        );
        for call in &case.calls {
            let fed = feed(&mut *subject, call);
            // Without a domain not even an empty call is taken by every metric.
            let is_empty = matches!(call, Call::Extend(rows) if rows.is_empty());
            if !is_whole(call) || is_empty {
                feed(&mut *single, call).ok();
                continue;
            }
            compare(call, fed.clone(), first_error(&mut *single, call))?;
            if fed.is_err() {
                // It moved up to the bad value: this history ends here.
                return Ok(());
            }
        }
        Ok(())
    });
    // The metrics of a pipeline are asked in the order in which they were added.
    every_pipeline("TAF09-R5", |(members, calls)| {
        let checked: Members = members
            .iter()
            .filter(|(place, ..)| *place < PIPELINE_METRICS)
            .cloned()
            .collect();
        if checked.is_empty() {
            return Ok(());
        }
        let mut subject = pipeline(&checked);
        let mut singles: Vec<_> = checked
            .iter()
            .map(|member| pipeline(&vec![member.clone()]))
            .collect();
        for call in calls {
            let fed = feed(&mut subject, call);
            let wanted = singles.iter_mut().try_for_each(|single| feed(single, call));
            compare(call, fed.clone(), wanted)?;
            if fed.is_err() {
                return Ok(());
            }
        }
        Ok(())
    });
}

/// How the levels of a constant growth may have been made.
const WAYS: [&str; 4] = ["product", "chain", "power", "exponential"];

#[derive(Debug, Clone)]
struct Growth {
    place: usize,
    /// The simple return of each side; `None` for one that moves.
    rates: [Option<f64>; 2],
    capital: f64,
    bars: usize,
    way: usize,
    seed: u64,
}

fn draw_growth(draw: &mut Draw, place: usize) -> Growth {
    let rate = |draw: &mut Draw| {
        let size = 10.0_f64.powf(draw.number(-7.0, -1.0));
        draw.of(&[size, size, -size, -size, 1.0, 30.0, -0.5, -0.99])
    };
    let mut rates = [Some(rate(draw)), Some(rate(draw))];
    if let Some(rate) = rates.get_mut(draw.within(0, 3)) {
        *rate = None;
    }
    Growth {
        place,
        rates,
        capital: 10.0_f64.powf(draw.number(-3.0, 9.0)),
        bars: draw.of(&[2, 3, 4, 5, 12, 40]),
        way: draw.within(0, WAYS.len() - 1),
        seed: draw.within(0, 1 << 40) as u64,
    }
}

impl Growth {
    /// The returns, and the levels that a caller would make from them.
    fn returns_and_levels(&self) -> (Series, Series) {
        let mut draw = Draw::new(self.seed);
        let mut returns = Series::default();
        let mut levels = Series::default();
        for (side, rate) in self.rates.iter().enumerate() {
            let own: Vec<f64> = (0..self.bars)
                .map(|_| rate.unwrap_or_else(|| draw.number(-0.03, 0.03)))
                .collect();
            let mut level = vec![self.capital];
            let mut product = 1.0;
            for (bar, simple_return) in own.iter().enumerate() {
                product *= 1.0 + simple_return;
                let bars = (bar + 1) as i32;
                level.push(match (WAYS[self.way], rate) {
                    ("chain", _) => level[bar] * (1.0 + simple_return),
                    ("power", Some(rate)) => self.capital * (1.0 + rate).powi(bars),
                    ("exponential", Some(rate)) => {
                        self.capital * (rate.ln_1p() * f64::from(bars)).exp()
                    }
                    _ => self.capital * product,
                });
            }
            if side == 0 {
                (returns.0, levels.0) = (own, level);
            } else {
                (returns.1, levels.1) = (own, level);
            }
        }
        (returns, levels)
    }

    fn is_small_enough(&self) -> bool {
        self.rates.iter().flatten().all(|rate| {
            let logarithm = (1.0 + rate).ln() * self.bars as f64;
            // The exponential of a large number has the error of that number.
            logarithm.abs()
                < if WAYS[self.way] == "exponential" {
                    1.0
                } else {
                    300.0
                }
        })
    }

    /// What the rounding of a level may move a result near zero by: more for a
    /// large growth, and more when it is divided by a small deviation.
    fn least_error(&self, returns: &Series) -> f64 {
        let growth = self
            .rates
            .iter()
            .flatten()
            .fold(1.0, |most, rate| rate.max(most));
        let deviation = |side: &[f64]| {
            let mean = side.iter().sum::<f64>() / side.len() as f64;
            let farthest = |most: f64, value: &f64| most.max((value - mean).abs());
            side.iter().fold(0.0, farthest)
        };
        let of_the_moving_side = [(&returns.0, self.rates[0]), (&returns.1, self.rates[1])]
            .into_iter()
            .filter(|(_, rate)| rate.is_none())
            .map(|(side, _)| deviation(side))
            .fold(0.01, f64::min);
        1.0e-14 * growth / of_the_moving_side
    }

    fn period_pnl(levels: &[f64]) -> Vec<f64> {
        levels.windows(2).map(|pair| pair[1] - pair[0]).collect()
    }
}

fn fewer_bars(growth: &Growth) -> Vec<Growth> {
    let shorter = growth.bars.checked_sub(1).filter(|&bars| bars >= 2);
    shorter
        .map(|bars| Growth {
            bars,
            ..growth.clone()
        })
        .into_iter()
        .collect()
}

fn value_of(class: &Class, input: Input, series: &Series) -> Option<f64> {
    let mut subject = (class.make)(NanPolicy::Omit);
    subject
        .select(input, series)
        .unwrap_or_else(|error| panic!("{} refused {series:?}: {error}", class.name));
    subject.values()[0].map(f64::from_bits)
}

/// Equity, and the P&L of that equity, give the answer of the returns.
fn is_the_answer_of_the_returns(class: &Class, growth: &Growth) -> Result<(), String> {
    let (returns, levels) = growth.returns_and_levels();
    let wanted = value_of(class, Input::Returns, &returns);
    let least_error = growth.least_error(&returns);
    let mut inputs = vec![(Input::Equity, levels.clone())];
    // A P&L of more than half the capital is no exact difference any more.
    if growth.rates.iter().flatten().all(|rate| *rate >= -0.5) {
        let capital = Input::Pnl([levels.0[0], levels.1[0]]);
        let of_levels = Series(Growth::period_pnl(&levels.0), Growth::period_pnl(&levels.1));
        inputs.push((capital, of_levels));
        // Of a running capital that the caller rounds too.
        let part = |returns: &[f64], levels: &[f64]| {
            let pairs = returns.iter().zip(levels);
            pairs.map(|(part, level)| part * level).collect()
        };
        let of_capital = Series(part(&returns.0, &levels.0), part(&returns.1, &levels.1));
        inputs.push((capital, of_capital));
    }
    for (input, series) in inputs {
        let got = value_of(class, input, &series);
        // A deviation is zero, and not only small.
        let is_deviation = ["AnnualizedVolatility", "TrackingError"].contains(&class.name);
        let least_error = if is_deviation && wanted == Some(0.0) {
            0.0
        } else {
            least_error
        };
        let same = match (got, wanted) {
            (Some(got), Some(wanted)) => {
                got.to_bits() == wanted.to_bits()
                    || (got - wanted).abs() <= 1.0e-7 * wanted.abs() + least_error
            }
            (got, wanted) => got.is_none() && wanted.is_none(),
        };
        if !same {
            return Err(format!(
                "{} from {input:?}: expected {wanted:?}, got {got:?}",
                class.name
            ));
        }
    }
    Ok(())
}

fn every_growth(
    id: &str,
    classes: &[Class],
    check: impl Fn(&Class, &Growth) -> Result<(), String>,
) {
    every(
        id,
        |draw, number| draw_growth(draw, number % classes.len()),
        fewer_bars,
        |growth| format!("{growth:?} by {}", WAYS[growth.way]),
        |growth| {
            if !growth.is_small_enough() {
                return Ok(());
            }
            check(&classes[growth.place], growth)
        },
    );
}

#[test]
fn taf09_r6_constant_growth_has_no_ratio_to_its_deviation() {
    let names = [
        "SharpeRatio",
        "DeflatedSharpeRatio",
        "ProbabilisticSharpeRatio",
    ];
    let ratios: Vec<Class> = equity_classes()
        .into_iter()
        .filter(|class| names.contains(&class.name))
        .collect();
    assert_eq!(ratios.len(), names.len());
    every_growth("TAF09-R6", &ratios, |class, growth| {
        let Some(rate) = growth.rates[0] else {
            return Ok(());
        };
        let returns = Series(vec![rate; growth.bars], Vec::new());
        let levels = Series(growth.returns_and_levels().1 .0, Vec::new());
        for (input, series) in [(Input::Returns, returns), (Input::Equity, levels)] {
            if let Some(value) = value_of(class, input, &series) {
                return Err(format!(
                    "{} from {input:?}: expected None, got {value}",
                    class.name
                ));
            }
        }
        Ok(())
    });
}

#[test]
fn taf09_r7_equity_gives_the_answer_of_its_returns() {
    every_growth("TAF09-R7", &equity_classes(), is_the_answer_of_the_returns);
}

/// Series of one kind whose returns deviate by `spread` of the smallest error
/// that the conversion can have, or more, and the returns as they are converted.
#[derive(Debug, Clone)]
struct Real {
    place: usize,
    input: Input,
    series: Series,
}

fn draw_real(draw: &mut Draw, place: usize) -> Real {
    let kind = draw.within(0, 3);
    let bars: i32 = draw.of(&[4, 5, 9, 30]);
    let capital = [draw.number(1.0, 1.0e6), draw.number(1.0, 1.0e6)];
    let mut side = |capital: f64| {
        let rates = [0.0, 0.01, -0.01, 0.4, -0.4, 9.0, -0.9];
        let rate: f64 = draw.of(&rates[..if kind == 3 { 5 } else { 7 }]);
        let mean = if kind == 3 && draw.one_in(2) {
            1.0e-18
        } else {
            rate
        };
        // Equity: from ten to a million times an epsilon of the growth. The
        // others are given as they are, so a tiny spread of theirs is real.
        let above = 10.0_f64.powf(draw.number(1.0, 6.0)) * f64::EPSILON;
        let spread = match kind {
            2 => above * (1.0 + rate.abs()),
            // The running capital has the rounding of every bar so far, of a
            // capital that was larger when it falls.
            3 => above * mean.abs() * bars as f64 * (1.0 + mean).min(1.0).powi(-bars),
            _ => above * if mean == 0.0 { 1.0e-18 } else { f64::abs(mean) },
        };
        let mut found = Vec::new();
        let mut level = capital;
        if kind == 2 {
            found.push(level);
        }
        for bar in 0..bars {
            let sign = if bar % 2 == 0 { 4.0 } else { -4.0 };
            let simple_return = mean + spread * (sign + draw.number(-1.0, 1.0));
            let next = level * (1.0 + simple_return);
            found.push(match kind {
                2 => next,
                3 => level * simple_return,
                _ => simple_return,
            });
            level = next;
        }
        found
    };
    let series = Series(side(capital[0]), side(capital[1]));
    let input = [
        Input::Returns,
        Input::LogReturns,
        Input::Equity,
        Input::Pnl(capital),
    ][kind];
    Real {
        place,
        input,
        series,
    }
}

/// The simple returns that the input converts to, each by one formula.
fn converted(input: Input, series: &Series) -> Series {
    let one = |values: &[f64], capital: f64| -> Vec<f64> {
        match input {
            Input::Returns => values.to_vec(),
            Input::LogReturns => values.iter().map(|value| value.exp_m1()).collect(),
            Input::Equity => values
                .windows(2)
                .map(|pair| pair[1] / pair[0] - 1.0)
                .collect(),
            _ => values
                .iter()
                .scan(capital, |level, pnl| {
                    let before = *level;
                    *level += pnl;
                    Some(pnl / before)
                })
                .collect(),
        }
    };
    let capital = match input {
        Input::Pnl(capital) => capital,
        _ => [0.0; 2],
    };
    Series(one(&series.0, capital[0]), one(&series.1, capital[1]))
}

/// Mean over sample deviation, straight from the formula of the class.
fn sharpe_ratio(returns: &[f64]) -> Option<f64> {
    let risk_free = (0.03_f64.ln_1p() / 252.0).exp_m1();
    let (mut mean, mut squares) = (0.0, 0.0);
    for (place, simple_return) in returns.iter().enumerate() {
        let excess = simple_return - risk_free;
        let delta: f64 = excess - mean;
        mean += delta / (place + 1) as f64;
        squares += delta * (excess - mean);
    }
    let deviation = (squares / (returns.len() - 1) as f64).sqrt();
    (deviation != 0.0).then(|| mean / deviation * 252.0_f64.sqrt())
}

#[test]
fn taf09_r8_a_real_deviation_keeps_its_result() {
    let classes = equity_classes();
    every(
        "TAF09-R8",
        |draw, number| draw_real(draw, number % classes.len()),
        |_| Vec::new(),
        |real| format!("{} {real:?}", classes[real.place].name),
        |real| {
            let class = &classes[real.place];
            let returns = converted(real.input, &real.series);
            // Nothing that is given as a return is ever called rounding.
            let wanted = value_of(class, Input::Returns, &returns);
            let got = value_of(class, real.input, &real.series);
            if got.map(f64::to_bits) != wanted.map(f64::to_bits) {
                return Err(format!("expected {wanted:?}, got {got:?}"));
            }
            let formula = sharpe_ratio(&returns.0);
            if class.name == "SharpeRatio" && wanted != formula {
                return Err(format!("expected {formula:?}, got {wanted:?}"));
            }
            Ok(())
        },
    );
    // Two returns of 1e-18 with a real spread, by the plain formula.
    let beta = classes.iter().find(|class| class.name == "Beta").unwrap();
    let tiny = Series(vec![1.0e-18, 3.0e-18], vec![2.0e-18, 1.0e-18]);
    let found = value_of(beta, Input::Returns, &tiny);
    assert!(
        found.is_some_and(|beta| (beta + 2.0).abs() < 1.0e-14),
        "TAF09-R8: Beta of {tiny:?} is {found:?}"
    );
}

/// What the documents of the pipeline say about metrics that a user wrote.
#[test]
fn a_user_metric_is_fed_before_those_of_the_crate() {
    let user = (PIPELINE_METRICS, NanPolicy::Omit, None);
    let sharpe = (0, NanPolicy::Omit, None);
    let members = vec![sharpe, user.clone(), user];
    let mut subject = pipeline(&members);
    let refused = Series(vec![0.5, 7.0], Vec::new());
    assert!(subject.select(Input::Returns, &refused).is_err());
    assert_eq!(subject.look(), pipeline(&members).look());
    let taken = Series(vec![0.5, 0.25], Vec::new());
    subject.select(Input::Equity, &taken).unwrap();
    assert!(subject.append(7.0).is_err());
    assert_eq!(subject.len(), 1);
}

/// A new metric must not be left out of these rules.
#[test]
fn every_metric_of_the_crate_is_here() {
    let source = include_str!("../../src/metrics/mod.rs");
    let mut exported: Vec<&str> = source
        .lines()
        .filter_map(|line| line.strip_prefix("pub use ")?.split("::").nth(1))
        .map(|name| name.trim_matches(['{', ';']).split(',').next().unwrap())
        .collect();
    exported.sort_unstable();
    let mut here: Vec<&str> = classes().iter().map(|class| class.name).collect();
    here.sort_unstable();
    assert_eq!(here, exported);
}
