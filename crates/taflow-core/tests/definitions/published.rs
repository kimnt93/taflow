//! TAF17-R1 to R4: the definitions that a source gives beside those of 0.1.2.
//! TAF17-R5 and R6: the two repairs that change nothing else.

use super::cases::{differs, near, shorter, walk};
use super::draw::{rule, Draw};
use taflow::indicators::*;

const TOLERANCE: f64 = 1e-9;

/// Periods and a series, in which a part of the bars is left out to get smaller.
#[derive(Debug, Clone)]
struct Case<T> {
    period: usize,
    bars: Vec<T>,
}

impl<T: Clone> Case<T> {
    fn smaller(&self) -> Vec<Self> {
        let with = |bars| Self {
            period: self.period,
            bars,
        };
        shorter(&self.bars).into_iter().map(with).collect()
    }

    /// The last `count` bars at a bar, when there are that many.
    fn window(&self, bar: usize, count: usize) -> Option<&[T]> {
        Some(&self.bars[(bar + 1).checked_sub(count)?..=bar])
    }
}

fn all_equal(mut values: impl Iterator<Item = f64>) -> bool {
    let first = values.next();
    values.all(|value| Some(value) == first)
}

/// The middle of the highest and the lowest price of a window, each moved to the last
/// bar along the least-squares line of the window.
fn middle_of_bands(window: &[f64]) -> Option<f64> {
    if window.iter().any(|price| !price.is_finite()) {
        return None;
    }
    let count = window.len() as f64;
    let mean = window.iter().sum::<f64>() / count;
    let centre = (count - 1.0) / 2.0;
    let (mut up, mut across) = (0.0, 0.0);
    for (bar, price) in window.iter().enumerate() {
        up += (bar as f64 - centre) * (price - mean);
        across += (bar as f64 - centre).powi(2);
    }
    let slope = if across == 0.0 { 0.0 } else { up / across };
    let moved = window
        .iter()
        .enumerate()
        .map(|(bar, price)| price + slope * (count - 1.0 - bar as f64));
    let highest = moved.clone().fold(f64::NEG_INFINITY, f64::max);
    let lowest = moved.fold(f64::INFINITY, f64::min);
    Some((highest + lowest) / 2.0)
}

fn is_the_middle_of_the_bands(case: &Case<f64>) -> Result<(), String> {
    let new = || ProjectionBands::new(case.period).unwrap();
    let mut bands = new().with_center(ProjectionCenter::Bands);
    let (mut mean, mut plain) = (new().with_center(ProjectionCenter::Mean), new());
    for (bar, &price) in case.bars.iter().enumerate() {
        let window = case.window(bar, case.period);
        let (got, wanted) = (bands.append(price), window.and_then(middle_of_bands));
        if !near(got, wanted, TOLERANCE) {
            return Err(differs(bar, wanted, got));
        }
        let today = window.map(|window| window.iter().sum::<f64>() / case.period as f64);
        for got in [mean.append(price), plain.append(price)] {
            let bits = |value: Option<f64>| value.filter(|v| !v.is_nan()).map(f64::to_bits);
            if bits(got) != bits(today) || got.is_some() != today.is_some() {
                return Err(format!("mean, {}", differs(bar, today, got)));
            }
        }
    }
    Ok(())
}

#[test]
fn taf17_r1_the_centre_is_that_of_the_projected_bands() {
    let last = |center| {
        let mut state = ProjectionBands::new(5).unwrap().with_center(center);
        [101.0, 102.0, 103.0, 104.0, 105.0].map(|price| state.append(price))[4]
    };
    assert_eq!(last(ProjectionCenter::Bands), Some(105.0), "TAF17-R1");
    assert_eq!(last(ProjectionCenter::Mean), Some(103.0), "TAF17-R1: mean");
    rule(
        "TAF17-R1",
        |draw, _| {
            let count = draw.within(0, 40);
            let mut bars: Vec<f64> = walk(draw, count, 9)
                .into_iter()
                .map(|ticks| ticks as f64 / 10.0)
                .collect();
            for price in &mut bars {
                if draw.one_in(60) {
                    *price = draw.of(&[f64::NAN, f64::INFINITY]);
                }
            }
            Case {
                period: draw.within(1, 9),
                bars,
            }
        },
        Case::smaller,
        is_the_middle_of_the_bands,
    );
}

/// High, low, close and volume in whole ticks.
type Candle = [i64; 4];

#[derive(Debug, Clone)]
struct Blocks {
    /// Of the structure and inside it.
    lengths: [usize; 2],
    atr_period: usize,
    threshold: f64,
    candles: Vec<Candle>,
}

impl Blocks {
    fn draw(draw: &mut Draw) -> Self {
        let count = draw.within(0, 50);
        let places = walk(draw, count, 5);
        let candles = places.into_iter().map(|close| {
            let reach = draw.of(&[1, 2, 3, 8]);
            let (above, below) = (draw.within(0, reach) as i64, draw.within(0, reach) as i64);
            [
                close + above,
                close - below,
                close,
                draw.within(1, 9) as i64,
            ]
        });
        let candles = candles.collect();
        Self {
            lengths: [draw.within(1, 4), draw.within(1, 2)],
            atr_period: draw.within(1, 6),
            threshold: draw.of(&[0.5, 1.0, 1.5, 2.0, f64::INFINITY]),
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

    /// The swing that a bar confirms: 1 for a high and -1 for a low, and its bar.
    fn swing(&self, bar: usize, length: usize) -> Option<(i64, usize)> {
        let start = bar.checked_sub(2 * length)?;
        let (centre, around) = (start + length, &self.candles[start..=bar]);
        let [high, low, ..] = self.candles[centre];
        let is_high = around.iter().all(|other| other[0] <= high);
        let is_low = around.iter().all(|other| other[1] >= low);
        match (is_high, is_low) {
            (true, false) => Some((1, centre)),
            (false, true) => Some((-1, centre)),
            _ => None,
        }
    }

    /// The price of a candle on the side of a direction, turned so that more is beyond.
    fn beyond(&self, bar: usize, side: i64) -> i64 {
        let [high, low, ..] = self.candles[bar];
        if side > 0 {
            high
        } else {
            -low
        }
    }

    /// Whether the range of each bar reaches the threshold. The average is that of the
    /// class, which TA-Lib confirms.
    fn volatile(&self) -> Vec<bool> {
        let mut average = AverageTrueRange::new(self.atr_period).unwrap();
        let reaches = |&[high, low, close, _]: &Candle| {
            let [high, low, close] = [high, low, close].map(|ticks| ticks as f64);
            average
                .append(high, low, close)
                .is_some_and(|average| high - low >= self.threshold * average)
        };
        self.candles.iter().map(reaches).collect()
    }
}

/// R2: a block is the candle of the last inner swing against the direction, when an
/// inner swing goes beyond the level of the structure.
fn is_one_candle(case: &Blocks) -> Result<(), String> {
    let [outer, inner] = case.lengths;
    let new = || OrderBlock::new(outer, inner, case.atr_period, case.threshold).unwrap();
    let mut state = new().with_extent(OrderBlockExtent::Candle);
    let volatile = case.volatile();
    // The level that each direction has to pass, and the blocks that no price crossed.
    let mut levels: [Option<i64>; 2] = [None; 2];
    let mut open: Vec<(i64, usize)> = Vec::new();
    for (bar, &[high, low, close, volume]) in case.candles.iter().enumerate() {
        let mut block = None;
        if let Some((side, swing)) = case.swing(bar, inner) {
            let place = usize::from(side < 0);
            let opposite = (0..bar)
                .rev()
                .filter_map(|bar| case.swing(bar, inner))
                .find(|&(other, _)| other != side);
            let reached = case.beyond(swing, side);
            match (levels[place], opposite) {
                (Some(level), Some((_, candle))) if reached > level && !volatile[candle] => {
                    block = Some((side, candle));
                    levels[place] = Some(reached);
                }
                _ => {}
            }
        }
        if let Some((side, swing)) = case.swing(bar, outer) {
            levels[usize::from(side < 0)] = Some(case.beyond(swing, side));
        }
        open.extend(block);
        // The candle is crossed where a price reaches its far side.
        let crossed =
            |&(side, candle): &(i64, usize)| case.beyond(bar, -side) >= case.beyond(candle, -side);
        let mitigated = open.iter().copied().rfind(crossed).map(|(side, _)| side);
        open.retain(|block| !crossed(block));

        let wanted = [
            block.map(|(side, _)| side),
            block.map(|(_, candle)| case.candles[candle][0]),
            block.map(|(_, candle)| case.candles[candle][1]),
            block.map(|(_, candle)| case.candles[candle][3]),
            mitigated,
        ];
        let [high, low, close, volume] = [high, low, close, volume].map(|ticks| ticks as f64);
        let value = state.append(high, low, close, volume);
        let got = [
            value.ob,
            value.top,
            value.bottom,
            value.ob_volume,
            value.mitigated,
        ]
        .map(|number| (!number.is_nan()).then_some(number as i64));
        if got != wanted {
            return Err(differs(bar, wanted, got));
        }
    }
    Ok(())
}

#[test]
fn taf17_r2_a_block_is_one_candle() {
    // High, low, close and volume. The low of bar 6 comes before the move to 14.2.
    let bars = [
        [10.2, 9.8, 10.0, 100.0],
        [11.2, 9.8, 11.0, 101.0],
        [12.2, 10.8, 12.0, 102.0],
        [12.2, 10.8, 11.0, 103.0],
        [11.2, 9.8, 10.0, 104.0],
        [10.2, 8.8, 9.0, 105.0],
        [9.2, 8.3, 8.5, 106.0],
        [9.7, 8.4, 9.5, 107.0],
        [11.2, 9.3, 11.0, 108.0],
        [12.7, 10.8, 12.5, 109.0],
        [14.2, 12.3, 14.0, 110.0],
        [14.1, 12.8, 13.0, 111.0],
    ];
    let last = |extent| {
        let mut state = OrderBlock::new(2, 1, 2, 9.0).unwrap().with_extent(extent);
        let value = bars.map(|[high, low, close, volume]| state.append(high, low, close, volume));
        let OrderBlockValue {
            ob,
            top,
            bottom,
            ob_volume,
            ..
        } = value[11];
        [ob, top, bottom, ob_volume]
    };
    assert_eq!(
        last(OrderBlockExtent::Candle),
        [1.0, 9.2, 8.3, 106.0],
        "TAF17-R2"
    );
    assert_eq!(
        last(OrderBlockExtent::Leg),
        [1.0, 14.2, 8.3, 107.0],
        "TAF17-R2: leg"
    );
    rule(
        "TAF17-R2",
        |draw, _| Blocks::draw(draw),
        Blocks::smaller,
        is_one_candle,
    );
}

/// The range of the sums of the deviations from the mean, over the deviation. `Err`
/// when only rounding keeps the returns apart.
fn rescaled_range(returns: &[f64]) -> Result<Option<f64>, ()> {
    if all_equal(returns.iter().copied()) {
        return Ok(None);
    }
    let count = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / count;
    let sums =
        (1..=returns.len()).map(|end| returns[..end].iter().map(|value| value - mean).sum::<f64>());
    let highest = sums.clone().fold(f64::NEG_INFINITY, f64::max);
    let lowest = sums.fold(f64::INFINITY, f64::min);
    let squares = returns.iter().map(|value| (value - mean).powi(2));
    let deviation = (squares.sum::<f64>() / count).sqrt();
    if deviation < 1e-9 {
        return Err(());
    }
    Ok(Some((highest - lowest) / deviation))
}

/// 2 - H of the log returns of a window, from R/S of all of them and of its halves.
fn dimension(prices: &[f64]) -> Result<Option<f64>, ()> {
    let is_price = |price: &f64| price.is_finite() && *price > 0.0;
    if !prices.iter().all(is_price) {
        return Ok(None);
    }
    let returns: Vec<f64> = prices
        .windows(2)
        .map(|two| (two[1] / two[0]).ln())
        .collect();
    let half = returns.len() / 2;
    let whole = rescaled_range(&returns)?;
    let halves = [
        rescaled_range(&returns[..half])?,
        rescaled_range(&returns[half..2 * half])?,
    ];
    let found: Vec<f64> = halves.into_iter().flatten().collect();
    let (Some(whole), false) = (whole, found.is_empty()) else {
        return Ok(Some(1.5));
    };
    let part = found.iter().sum::<f64>() / found.len() as f64;
    let slope = (whole / part).ln() / (returns.len() as f64 / half as f64).ln();
    Ok(Some(2.0 - slope.clamp(0.0, 1.0)))
}

fn is_the_dimension_of_the_returns(case: &Case<f64>) -> Result<(), String> {
    let mut state = FractalDimension::new(case.period)
        .unwrap()
        .with_rescaled_range_of(RescaledRangeOf::Returns);
    for (bar, &price) in case.bars.iter().enumerate() {
        let got = state.append(price);
        let wanted = case
            .window(bar, case.period + 1)
            .map_or(Ok(None), dimension);
        let Ok(wanted) = wanted else {
            continue;
        };
        if !near(got, wanted, 1e-6) {
            return Err(differs(bar, wanted, got));
        }
    }
    Ok(())
}

#[test]
fn taf17_r3_the_dimension_is_that_of_the_returns() {
    // Returns that turn each time have the smallest range for their deviation.
    let last = |of| {
        let mut state = FractalDimension::new(4).unwrap().with_rescaled_range_of(of);
        [100.0, 110.0, 100.0, 110.0, 100.0].map(|price| state.append(price))
    };
    let of_returns = last(RescaledRangeOf::Returns);
    assert_eq!(of_returns[..4], [None; 4], "TAF17-R3: warm-up");
    assert!(near(of_returns[4], Some(2.0), 1e-12), "TAF17-R3");
    assert!(
        last(RescaledRangeOf::Prices)[3].is_some(),
        "TAF17-R3: prices"
    );
    rule(
        "TAF17-R3",
        |draw, _| {
            let count = draw.within(0, 50);
            let mut bars: Vec<f64> = walk(draw, count, 9)
                .into_iter()
                .map(|ticks| (ticks + 500) as f64 / 10.0)
                .collect();
            for price in &mut bars {
                if draw.one_in(50) {
                    *price = draw.of(&[0.0, -3.0, f64::NAN, f64::INFINITY]);
                }
            }
            Case {
                period: draw.within(4, 12),
                bars,
            }
        },
        Case::smaller,
        is_the_dimension_of_the_returns,
    );
}

/// R4: the extreme from the last true condition on, found by looking back.
fn starts_at_a_true_condition(bars: &[(bool, i64)]) -> Result<(), String> {
    for before_first in [ExtremeBeforeFirst::Nan, ExtremeBeforeFirst::Start] {
        let mut highest = HighestSince::new().with_before_first(before_first);
        let mut lowest = LowestSince::new().with_before_first(before_first);
        for (bar, &(condition, price)) in bars.iter().enumerate() {
            let last = bars[..=bar].iter().rposition(|&(condition, _)| condition);
            let first = match before_first {
                ExtremeBeforeFirst::Nan => last,
                ExtremeBeforeFirst::Start => last.or(Some(0)),
            };
            let prices = |start: usize| bars[start..=bar].iter().map(|&(_, price)| price);
            let wanted = [
                first.and_then(|start| prices(start).max()),
                first.and_then(|start| prices(start).min()),
            ];
            let got = [
                highest.append(condition, price as f64),
                lowest.append(condition, price as f64),
            ];
            if got != wanted.map(|price| price.map(|price| price as f64)) {
                return Err(format!(
                    "{before_first:?}, bar {bar}: {wanted:?}, got {got:?}"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn taf17_r4_no_extreme_before_the_first_true_condition() {
    let bars = [(false, 9.0), (false, 5.0), (true, 3.0), (false, 4.0)];
    let highs = |before_first| {
        let mut state = HighestSince::new().with_before_first(before_first);
        bars.map(|(condition, price)| state.append(condition, price))
    };
    assert_eq!(
        highs(ExtremeBeforeFirst::Nan),
        [None, None, Some(3.0), Some(4.0)],
        "TAF17-R4"
    );
    assert_eq!(
        highs(ExtremeBeforeFirst::Start),
        [9.0, 9.0, 3.0, 4.0].map(Some),
        "TAF17-R4: start"
    );
    rule(
        "TAF17-R4",
        |draw, _| {
            let (rare, count) = (draw.within(1, 12), draw.within(0, 30));
            let prices = walk(draw, count, 9);
            prices
                .into_iter()
                .map(|price| (draw.one_in(rare), price))
                .collect::<Vec<_>>()
        },
        |bars| shorter(bars),
        |bars| starts_at_a_true_condition(bars),
    );
}

/// The sums of the products of the deviations, added up as 0.1.2 does: x with y, x
/// with itself and y with itself.
fn moments(pairs: &[(f64, f64)]) -> [f64; 3] {
    let count = pairs.len() as f64;
    let mean = |part: fn(&(f64, f64)) -> f64| pairs.iter().map(part).sum::<f64>() / count;
    let (mean_x, mean_y) = (mean(|pair| pair.0), mean(|pair| pair.1));
    let mut sums = [0.0; 3];
    for &(x, y) in pairs {
        let (x, y) = (x - mean_x, y - mean_y);
        sums[0] += x * y;
        sums[1] += x * x;
        sums[2] += y * y;
    }
    sums
}

fn hedge_ratio(pairs: &[(f64, f64)]) -> f64 {
    let [both, across, _] = moments(pairs);
    if across > 0.0 && !all_equal(pairs.iter().map(|pair| pair.0)) {
        both / across
    } else {
        0.0
    }
}

fn score(pairs: &[(f64, f64)]) -> f64 {
    let ratio = hedge_ratio(pairs);
    let spreads: Vec<f64> = pairs.iter().map(|&(x, y)| y - ratio * x).collect();
    let count = pairs.len() as f64;
    let mean = spreads.iter().sum::<f64>() / count;
    let squares = spreads
        .iter()
        .map(|spread| (spread - mean) * (spread - mean));
    let deviation = (squares.sum::<f64>() / count).sqrt();
    let still = |part: fn(&(f64, f64)) -> f64| all_equal(pairs.iter().map(part));
    if deviation > 0.0 && !still(|pair| pair.1) {
        (spreads[spreads.len() - 1] - mean) / deviation
    } else {
        0.0
    }
}

fn determination(pairs: &[(f64, f64)]) -> f64 {
    let [both, across, up] = moments(pairs);
    let still = |part: fn(&(f64, f64)) -> f64| all_equal(pairs.iter().map(part));
    let is_still = still(|pair| pair.0) || still(|pair| pair.1);
    if across * up == 0.0 || (is_still && (across * up).is_finite()) {
        0.0
    } else {
        (both / (across * up).sqrt()).powi(2)
    }
}

/// The changes of a window beside the prices before them.
fn half_life(prices: &[f64]) -> Option<f64> {
    let pairs: Vec<_> = prices
        .windows(2)
        .map(|two| (two[1] - two[0], two[0]))
        .collect();
    let [both, _, before] = moments(&pairs);
    let less = pairs.len() as f64 - 1.0;
    let (covariance, variance) = (both / less, before / less);
    let moves = variance > 0.0 && !all_equal(pairs.iter().map(|pair| pair.1));
    let speed = -covariance / variance;
    (moves && speed > 0.0).then_some(2.0_f64.ln() / speed)
}

/// The volatility of 0.1.2 from candles, with its sliding sum.
struct Sliding {
    period: usize,
    terms: Vec<f64>,
    sum: f64,
}

impl Sliding {
    fn append(&mut self, term: f64) -> Option<f64> {
        if let Some(oldest) = self.terms.len().checked_sub(self.period) {
            self.sum -= self.terms[oldest];
        }
        self.terms.push(term);
        self.sum += term;
        let window = &self.terms[self.terms.len().checked_sub(self.period)?..];
        if window.iter().all(|&term| term == 0.0) {
            return Some(0.0);
        }
        Some((self.sum / self.period as f64).sqrt() * 252.0_f64.sqrt() * 100.0)
    }
}

/// R5: a still window has the result of a flat one, and any other the bits of 0.1.2.
fn only_still_windows_change(case: &Case<(f64, f64)>) -> Result<(), String> {
    let period = case.period;
    let mut ratio = HedgeRatio::new(period).unwrap();
    let mut scores = SpreadZScore::new(period).unwrap();
    let mut explained = RollingCoefficientOfDetermination::new(period).unwrap();
    let mut life = OrnsteinUhlenbeckHalfLife::new(period).unwrap();
    let mut volatility = GarmanKlassYangZhang::new(period).unwrap();
    let mut sliding = Sliding {
        period,
        terms: Vec::new(),
        sum: 0.0,
    };
    let prices: Vec<f64> = case.bars.iter().map(|bar| bar.0).collect();
    for (bar, &(x, y)) in case.bars.iter().enumerate() {
        let window = case.window(bar, period);
        let start = (bar + 1).checked_sub(period + 1);
        // A candle that opens at the close before it and reaches as far as it goes.
        let open = prices[bar.saturating_sub(1)];
        let (high, low) = (open.max(x), open.min(x));
        let term = if open > 0.0 && x > 0.0 {
            0.5 * (high / low).ln().powi(2) - (2.0 * 2.0_f64.ln() - 1.0) * (x / open).ln().powi(2)
        } else {
            0.0
        };
        let candle = (bar > 0).then(|| sliding.append(term));
        let answers = [
            ("ratio", ratio.append(x, y), window.map(hedge_ratio)),
            ("score", scores.append(x, y), window.map(score)),
            (
                "explained",
                explained.append(x, y),
                window.map(determination),
            ),
            (
                "half life",
                life.append(x),
                start.and_then(|start| half_life(&prices[start..=bar])),
            ),
            (
                "volatility",
                volatility.append(open, high, low, x),
                candle.flatten(),
            ),
        ];
        // Every NaN is the same one.
        let bits = |value: Option<f64>| {
            value.map(|value| if value.is_nan() { f64::NAN } else { value }.to_bits())
        };
        for (name, got, wanted) in answers {
            if bits(got) != bits(wanted) {
                return Err(format!("{name}, {}", differs(bar, wanted, got)));
            }
        }
    }
    Ok(())
}

/// Prices of whole cents that often stand still, for some bars or for many.
fn still_prices(draw: &mut Draw, count: usize) -> Vec<f64> {
    let mut prices = Vec::with_capacity(count);
    let mut cents = 10_079;
    while prices.len() < count {
        if draw.one_in(2) {
            cents += draw.within(0, 60) as i64 - 30;
        }
        let most = draw.of(&[1, 1, 3, 20]);
        let bars = draw.within(1, most).min(count - prices.len());
        prices.extend(std::iter::repeat_n(cents as f64 / 100.0, bars));
    }
    prices
}

#[test]
fn taf17_r5_a_still_window_has_the_result_of_a_flat_one() {
    let mut ratio = HedgeRatio::new(7).unwrap();
    let last = (0..7).map(|_| ratio.append(100.79, 50.79)).last();
    assert_eq!(last, Some(Some(0.0)), "TAF17-R5");
    let mut score = SpreadZScore::new(7).unwrap();
    let last = (0..7).map(|_| score.append(100.79, 50.79)).last();
    assert_eq!(last, Some(Some(0.0)), "TAF17-R5: score");
    rule(
        "TAF17-R5",
        |draw, _| {
            let count = draw.within(0, 60);
            let mut series = [still_prices(draw, count), still_prices(draw, count)];
            for price in series.iter_mut().flatten() {
                if draw.one_in(200) {
                    *price = draw.of(&[f64::NAN, f64::INFINITY]);
                }
            }
            let [x, y] = series;
            Case {
                period: draw.within(1, 12),
                bars: x.into_iter().zip(y).collect(),
            }
        },
        Case::smaller,
        only_still_windows_change,
    );
}

/// R6: the first value is made of changes that happened, and each later one has the
/// bits of 0.1.2.
fn counts_only_real_changes(case: &Case<f64>) -> Result<(), String> {
    let mut state = RollSpread::new(case.period).unwrap();
    for (bar, &price) in case.bars.iter().enumerate() {
        let wanted = case.window(bar, case.period + 2).map(|prices| {
            let changes: Vec<f64> = prices.windows(2).map(|two| two[1] - two[0]).collect();
            let pairs: Vec<_> = changes.windows(2).map(|two| (two[1], two[0])).collect();
            let covariance = moments(&pairs)[0] / (pairs.len() as f64 - 1.0);
            2.0 * (0.0 - covariance).max(0.0).sqrt()
        });
        let got = state.append(price);
        if got.map(f64::to_bits) != wanted.map(f64::to_bits) || state.value() != got {
            return Err(differs(bar, wanted, got));
        }
    }
    Ok(())
}

#[test]
fn taf17_r6_the_first_spread_needs_real_changes() {
    let mut state = RollSpread::new(3).unwrap();
    let values = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0].map(|price| state.append(price));
    let twelve = Some(12.0_f64.sqrt());
    assert_eq!(values[..4], [None; 4], "TAF17-R6");
    assert!(near(values[4], twelve, 1e-12), "TAF17-R6: {values:?}");
    rule(
        "TAF17-R6",
        |draw, _| {
            let count = draw.within(0, 40);
            Case {
                period: draw.within(1, 9),
                bars: still_prices(draw, count),
            }
        },
        Case::smaller,
        counts_only_real_changes,
    );
}
