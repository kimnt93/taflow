//! What the rules draw, and how a case gets smaller.

use super::draw::Draw;

/// Cases with some items less: large parts first, then one at a time.
pub fn shorter<T: Clone>(items: &[T]) -> Vec<Vec<T>> {
    let sizes = std::iter::successors(Some(items.len()), |size| Some(size / 2));
    sizes
        .take_while(|&size| size > 0)
        .flat_map(|size| {
            (0..items.len())
                .step_by(size)
                .map(move |start| (start, size))
        })
        .map(|(start, size)| {
            let end = (start + size).min(items.len());
            [&items[..start], &items[end..]].concat()
        })
        .collect()
}

/// A walk in whole ticks that often stands still and comes back to where it was.
pub fn walk(draw: &mut Draw, bars: usize, step: usize) -> Vec<i64> {
    let mut place = draw.within(0, 40) as i64;
    (0..bars)
        .map(|_| {
            if !draw.one_in(4) {
                place += draw.within(0, 2 * step) as i64 - step as i64;
            }
            place
        })
        .collect()
}

/// Two results are equal, or both are missing, up to a relative tolerance.
pub fn near(got: Option<f64>, wanted: Option<f64>, tolerance: f64) -> bool {
    match (got, wanted) {
        (Some(got), Some(wanted)) => (got - wanted).abs() <= tolerance * (1.0 + wanted.abs()),
        (got, wanted) => got.is_none() && wanted.is_none(),
    }
}

/// The error of a bar whose result is another one.
pub fn differs<T: std::fmt::Debug>(bar: usize, wanted: T, got: T) -> String {
    format!("bar {bar}: expected {wanted:?}, got {got:?}")
}
