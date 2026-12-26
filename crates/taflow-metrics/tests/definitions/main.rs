//! Drawdown episodes that end where the equity is back at its peak, against
//! equities in whole ticks.
//!
//! `logic.json` holds the rules. A failure starts with the ID of its rule.

#[path = "../../../taflow-core/tests/definitions/cases.rs"]
mod cases;
#[path = "../../../taflow-core/tests/input_contract/draw.rs"]
mod draw;

use cases::{differs, near, shorter, walk};
use draw::{rule, Draw};
use taflow_metrics::metrics::{
    AverageDrawdown, ConditionalDrawdownAtRisk, MaximumDrawdownDuration,
};
use taflow_metrics::primitives::PeakTolerance;
use taflow_metrics::{MetricResult, NanPolicy};

#[derive(Debug, Clone, Copy)]
enum Input {
    Equity,
    Returns,
    LogReturns,
    Pnl,
}

#[derive(Debug, Clone)]
struct Case {
    input: Input,
    /// Ticks in a price of 1.
    ticks: i64,
    confidence: f64,
    /// In whole ticks, each above 0.
    equity: Vec<i64>,
}

impl Case {
    fn draw(draw: &mut Draw, lowest: i64) -> Self {
        let most = if draw.one_in(50) { 1_000 } else { 40 };
        let (count, step) = (draw.within(0, most), draw.of(&[1, 5, 20]));
        let equity = walk(draw, count, step);
        let least = equity.iter().copied().min().unwrap_or(0);
        Self {
            input: draw.of(&[Input::Equity, Input::Returns, Input::LogReturns, Input::Pnl]),
            ticks: draw.of(&[1, 10, 100, 1_000]),
            confidence: draw.of(&[0.95, 0.8, 0.5, 0.3]),
            equity: equity.iter().map(|place| place - least + lowest).collect(),
        }
    }

    fn smaller(&self) -> Vec<Self> {
        let with = |equity| Self {
            equity,
            ..self.clone()
        };
        shorter(&self.equity).into_iter().map(with).collect()
    }

    fn levels(&self) -> Vec<f64> {
        let ticks = self.ticks as f64;
        self.equity
            .iter()
            .map(|&place| place as f64 / ticks)
            .collect()
    }

    /// What the metric is given: one number less than the equity, except for an
    /// equity itself.
    fn numbers(&self) -> Vec<f64> {
        let levels = self.levels();
        let changes = |change: fn(f64, f64) -> f64| {
            levels
                .windows(2)
                .map(|pair| change(pair[0], pair[1]))
                .collect()
        };
        match self.input {
            Input::Equity => levels,
            Input::Returns => changes(|from, to| to / from - 1.0),
            Input::LogReturns => changes(|from, to| (to / from).ln()),
            Input::Pnl => changes(|from, to| to - from),
        }
    }

    /// The fall of each bar after the first below the highest equity so far.
    fn falls(&self) -> Vec<f64> {
        let mut highest = 0;
        let fall = |&place: &i64| {
            highest = highest.max(place);
            (highest - place) as f64 / highest as f64
        };
        self.equity.iter().map(fall).skip(1).collect()
    }

    /// Puts bars without a change into the equity.
    fn stands_still(&mut self, draw: &mut Draw, bars: usize) {
        if let Some(last) = self.equity.len().checked_sub(1) {
            let bar = draw.within(0, last);
            let still = vec![self.equity[bar]; bars];
            self.equity.splice(bar..bar, still);
        }
    }

    /// Lets some bars fall to one tick.
    fn crashes(&mut self, draw: &mut Draw) {
        for place in &mut self.equity {
            if draw.one_in(6) {
                *place = 1;
            }
        }
    }

    /// The largest fall of each run of bars below the peak, or at it.
    fn runs(&self) -> Vec<f64> {
        let falls = self.falls();
        falls
            .chunk_by(|one, next| (*one == 0.0) == (*next == 0.0))
            .map(|run| run.iter().copied().fold(0.0, f64::max))
            .collect()
    }

    /// The bars of the longest run below the peak and the one that ends it.
    fn longest_fall(&self) -> Option<usize> {
        let falls = self.falls();
        let runs = falls.split(|&fall| fall == 0.0).map(<[f64]>::len);
        runs.max().filter(|&bars| bars > 0).map(|bars| bars + 1)
    }
}

/// The state after the first numbers, which bind it to their kind.
macro_rules! start {
    ($state:expr, $case:expr, $numbers:expr) => {{
        let (mut state, numbers) = ($state, $numbers);
        let capital = $case.levels().first().copied().unwrap_or(1.0);
        match $case.input {
            Input::Equity => state.from_equity(numbers),
            Input::Returns => state.from_returns(numbers),
            Input::LogReturns => state.from_log_returns(numbers),
            Input::Pnl => state.from_pnl(numbers, capital),
        }
        .unwrap();
        state
    }};
}

fn average_drawdown() -> AverageDrawdown {
    AverageDrawdown::new(NanPolicy::Omit)
        .unwrap()
        .with_peak_tolerance(PeakTolerance::Rounding)
}

fn drawdown_at_risk(case: &Case) -> ConditionalDrawdownAtRisk {
    ConditionalDrawdownAtRisk::new(case.confidence, NanPolicy::Omit)
        .unwrap()
        .with_peak_tolerance(PeakTolerance::Rounding)
}

fn drawdown_duration() -> MaximumDrawdownDuration {
    MaximumDrawdownDuration::new(NanPolicy::Omit).unwrap()
}

/// The mean of the falls that reach the quantile, with `slack` below it.
fn at_risk(case: &Case, slack: f64) -> Option<f64> {
    let mut falls = case.runs();
    falls.sort_by(|one, other| other.total_cmp(one));
    let place = (falls.len().checked_sub(1)? as f64) * (1.0 - case.confidence);
    let (lower, upper) = (falls[place.floor() as usize], falls[place.ceil() as usize]);
    let quantile = lower + (upper - lower) * place.fract();
    let tail: Vec<f64> = falls
        .into_iter()
        .filter(|&fall| fall >= quantile - slack)
        .collect();
    Some(tail.iter().sum::<f64>() / tail.len() as f64)
}

fn counts_each_episode(case: &Case) -> Result<(), String> {
    let numbers = case.numbers();
    let got = start!(average_drawdown(), case, &numbers).value();
    let deep: Vec<f64> = case.runs().into_iter().filter(|&fall| fall > 0.0).collect();
    let mean = deep.iter().sum::<f64>() / deep.len().max(1) as f64;
    let wanted = (case.equity.len() > 1).then_some(mean);
    if !near(got, wanted, 1e-10) {
        return Err(format!("average: expected {wanted:?}, got {got:?}"));
    }

    // Two equal falls differ by rounding, so either is in the tail or not.
    let got = start!(drawdown_at_risk(case), case, &numbers).value();
    let (most, least) = (at_risk(case, -1e-10), at_risk(case, 1e-10));
    let is_between = match (got, least) {
        (Some(got), Some(least)) => {
            let most = most.filter(|most| !most.is_nan()).unwrap_or(f64::MAX);
            (least - 1e-10..=most + 1e-10).contains(&got)
        }
        (got, least) => got == least,
    };
    if !is_between {
        return Err(format!("at risk: expected {least:?}, got {got:?}"));
    }
    Ok(())
}

#[test]
fn taf08_r17_an_episode_ends_at_the_peak() {
    // Three falls of 10%; the third return ends back at the peak of 110.
    let equity = [100.0, 110.0, 99.0, 110.0, 99.0, 110.0, 99.0];
    let mut state = average_drawdown();
    let average = state.from_equity(&equity).unwrap().value();
    assert!(near(average, Some(0.1), 1e-15), "TAF08-R17: {average:?}");
    rule(
        "TAF08-R17",
        |draw, _| {
            let lowest = draw.of(&[1, 30, 700, 2_500]);
            let mut case = Case::draw(draw, lowest);
            if draw.one_in(4) {
                case.crashes(draw);
            }
            case
        },
        Case::smaller,
        counts_each_episode,
    );
}

fn keeps_a_fall_of_one_tick(case: &Case) -> Result<(), String> {
    let got = start!(average_drawdown(), case, &case.numbers()).value();
    let deep: Vec<f64> = case.runs().into_iter().filter(|&fall| fall > 0.0).collect();
    let wanted = deep.iter().sum::<f64>() / deep.len().max(1) as f64;
    let got = got.unwrap_or(0.0);
    if (got - wanted).abs() > wanted / 100.0 {
        return Err(differs(case.equity.len(), wanted, got));
    }
    Ok(())
}

#[test]
fn taf08_r18_a_fall_of_one_tick_is_a_drawdown() {
    // Down 10%, long without a change, up to one tick below the peak, down 20%.
    let mut equity = vec![9e8; 100_000];
    equity[0] = 1e9;
    equity.extend([1e9 - 0.01, 8e8]);
    let average = average_drawdown().from_equity(&equity).unwrap().value();
    assert!(near(average, Some(0.2), 1e-12), "TAF08-R18: {average:?}");
    rule(
        "TAF08-R18",
        |draw, _| {
            let lowest = draw.of(&[1_000_000_000, 100_000_000_000]);
            let mut case = Case::draw(draw, lowest);
            if draw.one_in(100) {
                case.stands_still(draw, 20_000);
            }
            case
        },
        Case::smaller,
        keeps_a_fall_of_one_tick,
    );
}

/// Bars that move by a hundredth without a new peak: their rounding adds up to 1e-10.
fn many_small_moves(peak: f64) -> Vec<f64> {
    let moves = (0..200_000).map(|bar| if bar % 2 == 0 { 9e5 } else { 9.09e5 });
    std::iter::once(peak).chain(moves).collect()
}

/// A peak, 10% down, up to 1e-11 below the peak, 20% down: one drawdown.
fn nearly_back_at(peak: f64) -> [f64; 4] {
    [1.0, 0.9, 1.0 - 1e-11, 0.8].map(|part| peak * part)
}

#[test]
fn taf08_r18_the_rounding_before_a_new_peak_does_not_count() {
    let mut equity = many_small_moves(1e6);
    equity.extend(nearly_back_at(2e6));
    let average = average_drawdown().from_equity(&equity).unwrap().value();
    // 10% below the first peak, 20% below the second.
    assert!(near(average, Some(0.15), 1e-9), "TAF08-R18: {average:?}");
}

#[test]
fn taf08_r19_the_rounding_before_a_reset_does_not_count() {
    let (before, after) = (many_small_moves(1e6), nearly_back_at(1e6));
    macro_rules! check {
        ($state:expr) => {{
            let mut state = $state;
            state.from_equity(&before).unwrap();
            state.reset();
            let value = state.from_equity(&after).unwrap().value();
            assert!(near(value, Some(0.2), 1e-9), "TAF08-R19: {value:?}");
        }};
    }
    check!(average_drawdown());
    check!(ConditionalDrawdownAtRisk::new(0.3, NanPolicy::Omit)
        .unwrap()
        .with_peak_tolerance(PeakTolerance::Rounding));
}

/// Compares each way to feed a state with the value of the whole input at once.
macro_rules! is_the_same_on_every_way {
    ($new:expr, $case:expr, $bits:expr) => {{
        let (case, numbers) = ($case, $case.numbers());
        let wanted = $bits(start!($new, case, &numbers).value());
        let mut state = start!($new, case, &[]);
        for round in ["new", "reset"] {
            let ticked: MetricResult<Vec<_>> =
                numbers.iter().map(|&number| state.append(number)).collect();
            let last = ticked.unwrap().last().copied().flatten();
            if $bits(last) != wanted || $bits(state.value()) != wanted {
                return Err(format!("{round}, bar by bar: {last:?}"));
            }
            state.reset();
            state = start!(state, case, &[]);
            for part in numbers.chunks(7) {
                state.extend(part).unwrap();
                state.extend(&[]).unwrap();
            }
            if $bits(state.value()) != wanted {
                return Err(format!("{round}, in chunks: {:?}", state.value()));
            }
            state.reset();
            state = start!(state, case, &[]);
        }
    }};
}

fn depths_are_the_same_on_every_way(case: &Case) -> Result<(), String> {
    let bits = |value: Option<f64>| value.map(f64::to_bits);
    is_the_same_on_every_way!(average_drawdown(), case, bits);
    is_the_same_on_every_way!(drawdown_at_risk(case), case, bits);
    Ok(())
}

#[test]
fn taf08_r19_every_way_gives_the_same_bits() {
    rule(
        "TAF08-R19",
        |draw, _| Case::draw(draw, 30),
        Case::smaller,
        depths_are_the_same_on_every_way,
    );
}

fn counts_the_longest_fall(case: &Case) -> Result<(), String> {
    let got = start!(drawdown_duration(), case, &case.numbers()).value();
    let wanted = case.longest_fall();
    if got != wanted {
        return Err(format!("expected {wanted:?}, got {got:?}"));
    }
    Ok(())
}

#[test]
fn taf15_r2_a_fall_lasts_until_the_equity_is_back_at_its_peak() {
    let falls = Case {
        input: Input::Equity,
        ticks: 1,
        confidence: 0.5,
        equity: vec![100, 95, 100, 90, 105],
    };
    for input in [Input::Equity, Input::Returns, Input::LogReturns, Input::Pnl] {
        let case = Case {
            input,
            ..falls.clone()
        };
        let got = start!(drawdown_duration(), &case, &case.numbers()).value();
        assert_eq!(got, Some(2), "TAF15-R2: from {input:?}");
    }
    rule(
        "TAF15-R2",
        |draw, _| {
            let lowest = draw.of(&[1, 30, 700, 2_500]);
            let mut case = Case::draw(draw, lowest);
            if draw.one_in(4) {
                case.crashes(draw);
            }
            case
        },
        Case::smaller,
        counts_the_longest_fall,
    );
}

#[test]
fn taf15_r3_a_fall_of_one_tick_counts() {
    // Down 10%, long without a change, up to one tick below the peak, down 20%.
    let mut equity = vec![9e8; 100_000];
    equity[0] = 1e9;
    equity.extend([1e9 - 0.01, 8e8]);
    let mut state = drawdown_duration();
    let bars = state.from_equity(&equity).unwrap().value();
    assert_eq!(bars, Some(100_002), "TAF15-R3");
    let mut state = drawdown_duration();
    let bars = state.from_equity(&[1e9, 1e9 - 0.01]).unwrap().value();
    assert_eq!(bars, Some(2), "TAF15-R3: one tick alone");
    rule(
        "TAF15-R3",
        |draw, _| {
            let lowest = draw.of(&[1_000_000_000, 100_000_000_000]);
            let mut case = Case::draw(draw, lowest);
            if draw.one_in(100) {
                case.stands_still(draw, 20_000);
            }
            case
        },
        Case::smaller,
        counts_the_longest_fall,
    );
}

#[test]
fn taf15_r4_every_way_gives_the_same_duration() {
    let mut state = drawdown_duration();
    state.from_equity(&many_small_moves(1e6)).unwrap();
    state.reset();
    let bars = state.from_equity(&nearly_back_at(1e6)).unwrap().value();
    assert_eq!(bars, Some(4), "TAF15-R4: the rounding before a reset");
    rule(
        "TAF15-R4",
        |draw, _| Case::draw(draw, 30),
        Case::smaller,
        |case| {
            is_the_same_on_every_way!(drawdown_duration(), case, |value: Option<usize>| value);
            Ok(())
        },
    );
}
