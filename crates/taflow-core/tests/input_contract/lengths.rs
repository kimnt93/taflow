//! R3: inputs of different length are refused before any state changes.

use taflow::indicators::*;
use taflow::TaError;

use super::draw::{rule, Draw};
use super::source;
use super::states::{methods, Method};

/// Bars before the call, a call with inputs of different length, and bars after it.
#[derive(Clone)]
struct Case<'a> {
    method: &'a Method,
    /// One series for each input. The call starts at bar `before`, and so do the
    /// bars after it, because the call must leave nothing behind.
    series: Vec<Vec<f64>>,
    before: usize,
    /// The length of each input of the call.
    lengths: Vec<usize>,
}

impl std::fmt::Debug for Case<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Method { name, inputs, .. } = self.method;
        write!(
            f,
            "{name}, {} bars, then lengths {:?} of {inputs:?}, series {:?}",
            self.before, self.lengths, self.series
        )
    }
}

impl Case<'_> {
    fn part(&self, start: usize, end: usize) -> Vec<&[f64]> {
        self.series
            .iter()
            .map(|series| &series[start..end])
            .collect()
    }

    fn bars(&self) -> usize {
        self.series[0].len()
    }
}

/// Bars that fit the names of the inputs.
fn draw_series(draw: &mut Draw, inputs: &[&str], bars: usize) -> Vec<Vec<f64>> {
    let mut series = vec![Vec::with_capacity(bars); inputs.len()];
    let mut last = 100.0;
    for _ in 0..bars {
        let mut price = |least: usize, most: usize| draw.within(least, most) as f64 / 8.0;
        let open = last;
        let close = open + price(0, 32) - 2.0;
        let high = f64::max(open, close) + price(0, 8);
        let low = f64::min(open, close) - price(0, 8);
        last = close;
        for (series, &input) in series.iter_mut().zip(inputs) {
            series.push(match input {
                "open" => open,
                "high" => high,
                "low" => low,
                "close" => close,
                "volume" => draw.within(1, 900) as f64,
                "anchor" => f64::from(u8::from(draw.one_in(9))),
                "periods" => draw.within(2, 6) as f64,
                _ => draw.within(0, 80) as f64 / 8.0 - 5.0,
            });
        }
    }
    series
}

fn same(what: &str, got: String, wanted: String) -> Result<(), String> {
    if got == wanted {
        return Ok(());
    }
    Err(format!("{what}: expected {wanted}, got {got}"))
}

/// Compares a state that saw the call with one that did not.
fn keeps(case: &Case) -> Result<(), String> {
    let first = case.lengths[0];
    let Some(&other) = case.lengths.iter().find(|&&length| length != first) else {
        return Ok(());
    };
    let (mut state, mut untouched) = ((case.method.make)(), (case.method.make)());
    let past = case.part(0, case.before);
    for state in [&mut state, &mut untouched] {
        state.extend(&past).map_err(|error| error.to_string())?;
    }
    let call: Vec<&[f64]> = case
        .series
        .iter()
        .zip(&case.lengths)
        .map(|(series, length)| &series[case.before..case.before + length])
        .collect();
    let wanted = TaError::LengthMismatch {
        expected: first,
        got: other,
    };
    same(
        "the answer of the call",
        format!("{:?}", state.extend(&call)),
        format!("{:?}", Err::<(), _>(wanted)),
    )?;
    same("the state after it", state.seen(), untouched.seen())?;
    let middle = case.before + (case.bars() - case.before) / 2;
    for bar in case.before..middle {
        let values: Vec<f64> = case.series.iter().map(|series| series[bar]).collect();
        let what = format!("bar {bar}, appended later");
        same(&what, state.append(&values), untouched.append(&values))?;
    }
    let rest = case.part(middle, case.bars());
    for state in [&mut state, &mut untouched] {
        state.extend(&rest).map_err(|error| error.to_string())?;
    }
    same("the bars added later", state.seen(), untouched.seen())
}

/// Cases with one thing less: a bar, or one value in one input of the call.
fn smaller<'a>(case: &Case<'a>) -> Vec<Case<'a>> {
    let mut found = Vec::new();
    let call = *case.lengths.iter().max().unwrap();
    for (bar, count) in [(0, case.before / 2), (0, 1), (case.bars() - 1, 1)] {
        let past = bar < case.before;
        if count == 0 || !past && case.bars() == case.before + call {
            continue;
        }
        let mut less = case.clone();
        for series in &mut less.series {
            series.drain(bar..bar + count);
        }
        less.before -= if past { count } else { 0 };
        found.push(less);
    }
    for input in 0..case.lengths.len() {
        if case.lengths[input] > 0 {
            let mut less = case.clone();
            less.lengths[input] -= 1;
            found.push(less);
        }
    }
    found
}

/// The number of bars after which the state has a value.
fn warm_up(method: &Method, series: &[Vec<f64>]) -> usize {
    let mut state = (method.make)();
    let mut bars = 0;
    while !state.warm() {
        let bar: Vec<f64> = series.iter().map(|series| series[bars]).collect();
        state.append(&bar);
        bars += 1;
    }
    bars
}

#[test]
fn taf06_r3_each_input_short_long_or_empty() {
    let mut draw = Draw::seeded(16);
    for method in &methods() {
        let series = draw_series(&mut draw, method.inputs, 160);
        let warm = warm_up(method, &series);
        for before in [0, warm / 2, warm + 20] {
            for input in 0..method.inputs.len() {
                for length in [11, 13, 0] {
                    let mut lengths = vec![12; method.inputs.len()];
                    lengths[input] = length;
                    let series = series
                        .iter()
                        .map(|series| series[..before + 40].to_vec())
                        .collect();
                    let case = Case {
                        method,
                        series,
                        before,
                        lengths,
                    };
                    if let Err(why) = keeps(&case) {
                        panic!("TAF06-R3: {why}; {case:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn taf06_r3_drawn_lengths() {
    let methods = methods();
    let draw_case = |draw: &mut Draw, number: usize| {
        let method = &methods[number % methods.len()];
        let longest = draw.of(&[12, 12, 60]);
        let before = draw.within(0, longest);
        let most = draw.within(1, 20);
        let mut lengths: Vec<_> = method.inputs.iter().map(|_| most).collect();
        while lengths.iter().all(|&length| length == lengths[0]) {
            for length in &mut lengths {
                if draw.one_in(2) {
                    *length = draw.within(0, most);
                }
            }
        }
        let bars = before + most + draw.within(0, 20);
        Case {
            method,
            series: draw_series(draw, method.inputs, bars),
            before,
            lengths,
        }
    };
    rule("TAF06-R3", draw_case, smaller, keeps);
}

#[test]
fn taf06_r3_the_example_of_the_rule() {
    let series = draw_series(&mut Draw::seeded(3), &["high", "low", "close"], 200);
    let [high, low, close] = [&series[0], &series[1], &series[2]];
    let mut state = AverageDirectionalIndex::new(14).unwrap();
    let mut output = Vec::new();
    let answer = state.try_extend_slices_into(&high[..100], &low[..60], &close[..100], &mut output);
    assert!(
        matches!(
            answer,
            Err(TaError::LengthMismatch {
                expected: 100,
                got: 60
            })
        ),
        "TAF06-R3: 100/60/100 gives {answer:?}"
    );
    assert!(output.is_empty(), "TAF06-R3: the output has {output:?}");
    state
        .try_extend_slices_into(&high[..100], &low[..100], &close[..100], &mut output)
        .unwrap();
    assert_eq!(output.len(), 100, "TAF06-R3: 100/100/100");
}

/// The methods that cut their inputs, each with the one that replaced it.
const CUT: [&str; 5] = [
    "AverageDirectionalIndex::extend_slices_into",
    "AverageDirectionalIndexRating::extend_slices_into",
    "ParabolicSar::extend_slice_into",
    "ParabolicSarExtended::extend_slice_into",
    "PlusDirectionalIndicator::extend_slices_into",
];

#[test]
fn every_state_with_several_series_is_in_the_table() {
    let mut declared: Vec<String> = source::functions()
        .iter()
        .filter(|function| function.takes_self() && function.series().len() > 1)
        .filter(|function| !CUT.contains(&function.name.as_str()))
        .map(|function| format!("{}{:?}", function.name, function.series()))
        .collect();
    let mut listed: Vec<String> = methods()
        .iter()
        .map(|method| format!("{}{:?}", method.name, method.inputs))
        .collect();
    declared.sort();
    listed.sort();
    assert_eq!(declared, listed);
}

/// The deprecated methods still cut to the shortest input, with the same bits.
#[test]
#[allow(deprecated)]
fn the_deprecated_methods_keep_their_result() {
    let series = draw_series(&mut Draw::seeded(5), &["high", "low", "close"], 200);
    let [high, low, close] = [&series[0][..], &series[1][..], &series[2][..]];
    macro_rules! compare {
        ($state:expr, $old:ident, $new:ident, $($input:ident),*) => {
            for lengths in [[200, 200, 200], [200, 60, 200], [0, 200, 200], [90, 91, 92]] {
                let [mut old, mut new] = [$state, $state];
                let (mut cut, mut wanted) = (vec![7.0], vec![7.0]);
                let mut length = lengths.into_iter();
                old.$old($(&$input[..length.next().unwrap()],)* &mut cut);
                let used = [$(stringify!($input)),*].len();
                let shortest = *lengths[..used].iter().min().unwrap();
                new.$new($(&$input[..shortest],)* &mut wanted).unwrap();
                let seen = |state: Option<f64>, output: &[f64]| format!("{state:?} {output:?}");
                assert_eq!(seen(old.value(), &cut), seen(new.value(), &wanted), "{lengths:?}");
                assert_eq!(cut.len(), shortest + 1, "{lengths:?}");
            }
        };
    }
    compare!(
        AverageDirectionalIndex::new(14).unwrap(),
        extend_slices_into,
        try_extend_slices_into,
        high,
        low,
        close
    );
    compare!(
        AverageDirectionalIndexRating::new(14).unwrap(),
        extend_slices_into,
        try_extend_slices_into,
        high,
        low,
        close
    );
    compare!(
        PlusDirectionalIndicator::new(14).unwrap(),
        extend_slices_into,
        try_extend_slices_into,
        high,
        low,
        close
    );
    compare!(
        ParabolicSar::default(),
        extend_slice_into,
        try_extend_slice_into,
        high,
        low
    );
    compare!(
        ParabolicSarExtended::default(),
        extend_slice_into,
        try_extend_slice_into,
        high,
        low
    );
}
