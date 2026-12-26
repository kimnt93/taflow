//! The rules of issue 17 for equal candle ends and for a small money flow, on
//! the real code.
//!
//! `logic.json` holds the rules. A failure starts with the ID of its rule.
//! `LOGIC_CASES` is the number of drawn cases of a rule, `LOGIC_SEED` the seed.
//! All prices, volumes and sums of a drawn case are exact in binary, so the
//! expected answer needs no tolerance where a rule has an edge.

mod talib_edge;

use talib_edge::cases::{drawn, Draw};
use talib_edge::ways::{candle_ways, flow_ways, Bar, CandleClass, CANDLES};

/// Which end of the outer body the inner body reaches.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Inside,
    Equal,
    Outside,
}

fn is_white(bar: &Bar) -> bool {
    bar.close >= bar.open
}

fn body(bar: &Bar) -> f64 {
    (bar.close - bar.open).abs()
}

/// The low and the high end of `inner` against those of `outer`.
fn ends(outer: &Bar, inner: &Bar) -> [End; 2] {
    let (low, high) = (inner.open.min(inner.close), inner.open.max(inner.close));
    let end = |distance: f64| match distance {
        inside if inside > 0.0 => End::Inside,
        outside if outside < 0.0 => End::Outside,
        _ => End::Equal,
    };
    [
        end(low - outer.open.min(outer.close)),
        end(outer.open.max(outer.close) - high),
    ]
}

/// R6 for the engulfing: the second body is the outer one, of the other colour.
/// The first output of TA-Lib is on the third bar.
fn engulfing(bars: &[Bar]) -> i32 {
    let [_, .., first, second] = bars else {
        return 0;
    };
    if is_white(first) == is_white(second) {
        return 0;
    }
    let size = match ends(second, first) {
        [End::Outside, _] | [_, End::Outside] | [End::Equal, End::Equal] => 0,
        [End::Equal, _] | [_, End::Equal] => 80,
        _ => 100,
    };
    if is_white(second) {
        size
    } else {
        -size
    }
}

/// R6 for the two harami classes: the first body is the outer one. It is longer
/// than the average of the ten before it, and the second is not longer than its
/// own limit. The signal is against the colour of the first.
fn harami(bars: &[Bar], limit: impl Fn(&[Bar]) -> f64) -> i32 {
    let Some(from) = bars.len().checked_sub(12) else {
        return 0;
    };
    let bars = &bars[from..];
    let (first, second) = (&bars[10], &bars[11]);
    let average = bars[..10].iter().map(body).sum::<f64>() / 10.0;
    if body(first) <= average || body(second) > limit(&bars[1..11]) {
        return 0;
    }
    let size = match ends(first, second) {
        [End::Outside, _] | [_, End::Outside] => 0,
        [End::Inside, End::Inside] => 100,
        _ => 80,
    };
    if is_white(first) {
        -size
    } else {
        size
    }
}

fn expected_signal(class: CandleClass, bars: &[Bar]) -> i32 {
    match class {
        CandleClass::Engulfing => engulfing(bars),
        CandleClass::Harami => harami(bars, |ten| ten.iter().map(body).sum::<f64>() / 10.0),
        CandleClass::HaramiCross => harami(bars, |ten| {
            0.1 * (ten.iter().map(|bar| bar.high - bar.low).sum::<f64>() / 10.0)
        }),
    }
}

fn signals_are_right(class: CandleClass, bars: &[Bar], chunks: &[usize]) -> Result<(), String> {
    let wanted: Vec<i32> = (1..=bars.len())
        .map(|end| expected_signal(class, &bars[..end]))
        .collect();
    for (way, got) in candle_ways(class, bars, chunks) {
        if got.len() != wanted.len() {
            let (got, wanted) = (got.len(), wanted.len());
            return Err(format!("{way}: expected {wanted} bars, got {got}"));
        }
        if let Some(bar) = (0..got.len()).find(|&bar| got[bar] != wanted[bar]) {
            return Err(format!(
                "{class:?}, {way}, bar {bar}: expected {}, got {}",
                wanted[bar], got[bar]
            ));
        }
    }
    Ok(())
}

/// Small bodies, now and then a long one and after it one whose ends lie on, just
/// beside or far from the ends of the long one. Prices are whole numbers.
fn draw_bars(draw: &mut Draw) -> Vec<Bar> {
    let mut bars: Vec<Bar> = Vec::new();
    let mut around = None;
    for _ in 0..draw.within(0, 30) {
        let (open, close) = match around.take() {
            Some((one, other)) => {
                let near = |draw: &mut Draw, end: i64| end + draw.of(&[-1, 0, 0, 0, 1]);
                let ends = (near(draw, one), near(draw, other));
                if draw.one_in(2) {
                    ends
                } else {
                    (ends.1, ends.0)
                }
            }
            None => {
                let open = 100 + draw.within(0, 6) as i64;
                let size = draw.of(&[0, 0, 1, 1, 2, 3, 8, 9]);
                (
                    open,
                    if draw.one_in(2) {
                        open + size
                    } else {
                        open - size
                    },
                )
            }
        };
        if draw.one_in(3) || (close - open).abs() > 7 {
            around = Some((open, close));
        }
        let shadow = draw.of(&[0, 0, 1, 40, 90]);
        bars.push(Bar {
            open: open as f64,
            high: (open.max(close) + shadow) as f64,
            low: (open.min(close) - shadow) as f64,
            close: close as f64,
            volume: 0.0,
        });
    }
    bars
}

fn bar(open: f64, close: f64, shadow: f64) -> Bar {
    Bar {
        open,
        high: open.max(close) + shadow,
        low: open.min(close) - shadow,
        close,
        volume: 0.0,
    }
}

/// The two cases of the manifest, and a harami with both ends equal.
fn fixed_bars() -> Vec<Vec<Bar>> {
    let still = |last: [Bar; 2]| {
        let mut bars = vec![bar(100.0, 101.0, 40.0); 10];
        bars[0] = bar(100.0, 100.0, 40.0);
        bars.extend(last);
        bars
    };
    let mut fixed = vec![
        vec![
            bar(11.0, 11.0, 0.0),
            bar(12.0, 10.0, 0.0),
            bar(10.0, 13.0, 0.0),
        ],
        vec![
            bar(11.0, 11.0, 0.0),
            bar(12.0, 10.0, 0.0),
            bar(10.0, 12.0, 0.0),
        ],
        vec![
            bar(11.0, 11.0, 0.0),
            bar(12.0, 10.0, 0.0),
            bar(9.0, 13.0, 0.0),
        ],
        still([bar(100.0, 110.0, 0.0), bar(110.0, 109.0, 0.0)]),
        still([bar(100.0, 110.0, 0.0), bar(109.0, 108.0, 0.0)]),
    ];
    let mut both = vec![bar(100.0, 111.0, 200.0); 10];
    both[0] = bar(100.0, 100.0, 200.0);
    both.extend([bar(100.0, 110.0, 200.0), bar(110.0, 100.0, 200.0)]);
    fixed.push(both);
    fixed
}

#[test]
fn taf07_r6_equal_candle_ends_give_the_signal_of_talib() {
    for bars in fixed_bars() {
        for class in CANDLES {
            signals_are_right(class, &bars, &[1, 3])
                .unwrap_or_else(|why| panic!("TAF07-R6: {why}; a fixed case {bars:?}"));
        }
    }
    drawn("TAF07-R6", draw_bars, |bars, chunks| {
        CANDLES
            .into_iter()
            .try_for_each(|class| signals_are_right(class, bars, chunks))
    });
}

/// R7: the flow of a bar is its typical price times its volume, positive when the
/// price rose and negative when it fell. At a price below zero the amount is below
/// zero as well, on the same side.
fn expected_index(bars: &[Bar], period: usize) -> Option<f64> {
    let last = bars.len().checked_sub(period + 1)?;
    let price = |bar: &Bar| (bar.high + bar.low + bar.close) / 3.0;
    let (mut positive, mut total) = (0.0, 0.0);
    for pair in bars[last..].windows(2) {
        let flow = price(&pair[1]) * pair[1].volume;
        if price(&pair[1]) > price(&pair[0]) {
            positive += flow;
        }
        if price(&pair[1]) != price(&pair[0]) {
            total += flow;
        }
    }
    Some(if total < 1.0 {
        0.0
    } else {
        100.0 * (positive / total)
    })
}

fn index_is_right(period: usize, bars: &[Bar], chunks: &[usize]) -> Result<(), String> {
    for (way, got) in flow_ways(period, bars, chunks) {
        if got.len() != bars.len() {
            let (got, wanted) = (got.len(), bars.len());
            return Err(format!("{way}: expected {wanted} bars, got {got}"));
        }
        for (bar, &got) in got.iter().enumerate() {
            let right = match expected_index(&bars[..=bar], period) {
                None => got.is_nan(),
                // The edge is exact; the index itself is rounded in another order.
                Some(0.0) => got == 0.0,
                Some(wanted) => (got - wanted).abs() <= 1e-10 * wanted.abs().max(1.0),
            };
            if !right {
                let wanted = expected_index(&bars[..=bar], period);
                return Err(format!(
                    "period {period}, {way}, bar {bar}: expected {wanted:?}, got {got}"
                ));
            }
        }
    }
    Ok(())
}

/// Prices of 1, 2 and 4, in half of the cases of both signs, and volumes in steps of
/// 1/64, so that the flow of a window is often exactly 1 or one step beside it.
fn draw_flows(draw: &mut Draw) -> Vec<Bar> {
    let volumes = [0.0, 0.0, 0.0, 1.0, 16.0, 31.0, 32.0, 33.0, 63.0, 64.0, 65.0];
    let large = draw.one_in(4);
    let both_signs = draw.one_in(2);
    (0..draw.within(0, 24))
        .map(|_| {
            let mut price = draw.of(&[1.0, 1.0, 1.0, 2.0, 4.0]);
            if both_signs && draw.one_in(2) {
                price = -price;
            }
            let volume = draw.of(&volumes) / 64.0;
            Bar {
                open: price,
                high: price,
                low: price,
                close: price,
                volume: if large { 1024.0 * volume } else { volume },
            }
        })
        .collect()
}

/// One rise from 1 to 2 with a flow of `flow`, then still bars.
fn one_rise(flow: f64) -> Vec<Bar> {
    [
        (1.0, 5.0),
        (2.0, flow / 2.0),
        (2.0, 7.0),
        (2.0, 7.0),
        (2.0, 7.0),
    ]
    .map(|(price, volume)| Bar {
        open: price,
        high: price,
        low: price,
        close: price,
        volume,
    })
    .to_vec()
}

#[test]
fn taf07_r7_the_money_flow_index_is_zero_below_a_flow_of_one() {
    let below = f64::from_bits(1.0_f64.to_bits() - 1);
    let above = f64::from_bits(1.0_f64.to_bits() + 1);
    for (flow, wanted) in [(0.0, 0.0), (below, 0.0), (1.0, 100.0), (above, 100.0)] {
        let bars = one_rise(flow);
        assert_eq!(expected_index(&bars[..3], 2), Some(wanted));
        index_is_right(2, &bars, &[1, 2])
            .unwrap_or_else(|why| panic!("TAF07-R7: {why}; a flow of {flow}"));
    }
    let falls = [-1.0, -2.0, -3.0].map(|price| Bar {
        open: price,
        high: price,
        low: price,
        close: price,
        volume: 10.0,
    });
    assert_eq!(expected_index(&falls, 2), Some(0.0));
    index_is_right(2, &falls, &[1, 2])
        .unwrap_or_else(|why| panic!("TAF07-R7: {why}; a fall below zero"));
    drawn("TAF07-R7", draw_flows, |bars, chunks| {
        (2..5).try_for_each(|period| index_is_right(period, bars, chunks))
    });
}
