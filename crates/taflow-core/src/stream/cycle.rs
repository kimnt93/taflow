// Hilbert Transform Cycle Indicators
//
// Faithful port of C TA-Lib Hilbert Transform indicators.
// All 5 indicators (HT_DCPERIOD, HT_DCPHASE, HT_PHASOR, HT_SINE, HT_TRENDMODE)
// use the same even/odd alternating Hilbert transform algorithm.
//
// Key implementation details matching C TA-Lib:
// - WMA(4) price smoother using running periodWMASub/periodWMASum
// - Even/odd alternating Hilbert transform with 3-element circular buffers
// - I1 = detrender delayed 3 bars via I1ForOddPrev2/3 and I1ForEvenPrev2/3
// - Period = 360 / (atan(Im/Re) * rad2Deg)
// - DC Phase uses circular buffer of 50 smoothed prices

pub(crate) const CONST_DEG2RAD_BY360: f64 = 2.0 * std::f64::consts::PI; // atan(1) * 8

const A: f64 = 0.0962;
const B: f64 = 0.5769;

pub(crate) const SMOOTH_PRICE_SIZE: usize = 50;

// ============================================================
// Precomputed Fourier angles for the DC-phase component loop
// ============================================================

/// Flattened triangular table of `(sin, cos)` of `i * 2π / count` for
/// `count` in `1..=SMOOTH_PRICE_SIZE` and `i` in `0..count`.
///
/// The DC-phase loop in HT_DCPHASE/HT_SINE/HT_TRENDMODE evaluates
/// `sin(i * 2π / count)` and `cos(i * 2π / count)` up to 50 times per bar,
/// which dominates the whole Hilbert pipeline.  The angles only depend on
/// `(i, count)` with `count <= 50`, so they are computed once with the exact
/// same expression the per-bar loop used (bit-identical values) and reused.
const DC_SIN_COS_LEN: usize = SMOOTH_PRICE_SIZE * (SMOOTH_PRICE_SIZE + 1) / 2;
static DC_SIN_COS: std::sync::OnceLock<[(f64, f64); DC_SIN_COS_LEN]> = std::sync::OnceLock::new();

/// Returns the `(sin, cos)` pairs of `i * 2π / count` for `i` in `0..count`.
///
/// `count` must be at most [`SMOOTH_PRICE_SIZE`]; `count == 0` yields an
/// empty slice, matching the degenerate loop in TA-Lib's warm-up bars.
#[inline]
pub(crate) fn dc_sin_cos(count: usize) -> &'static [(f64, f64)] {
    debug_assert!(count <= SMOOTH_PRICE_SIZE);
    let table = DC_SIN_COS.get_or_init(|| {
        let mut table = [(0.0_f64, 0.0_f64); DC_SIN_COS_LEN];
        for count in 1..=SMOOTH_PRICE_SIZE {
            let base = count * (count - 1) / 2;
            for (i, entry) in table[base..base + count].iter_mut().enumerate() {
                let angle = (i as f64 * CONST_DEG2RAD_BY360) / count as f64;
                *entry = (angle.sin(), angle.cos());
            }
        }
        table
    });
    let base = count * count.saturating_sub(1) / 2;
    &table[base..base + count]
}

// ============================================================
// Hilbert Transform variables for one signal (even/odd buffers)
// ============================================================

pub(crate) struct HilbertVars {
    pub(crate) odd: [f64; 3],
    pub(crate) even: [f64; 3],
    pub(crate) prev_odd: f64,
    pub(crate) prev_even: f64,
    pub(crate) prev_input_odd: f64,
    pub(crate) prev_input_even: f64,
}

impl HilbertVars {
    pub(crate) fn new() -> Self {
        Self {
            odd: [0.0; 3],
            even: [0.0; 3],
            prev_odd: 0.0,
            prev_even: 0.0,
            prev_input_odd: 0.0,
            prev_input_even: 0.0,
        }
    }
}

/// Perform the Hilbert transform for an even bar.
/// Returns the transformed value.
#[inline(always)]
pub(crate) fn do_hilbert_even(
    vars: &mut HilbertVars,
    input: f64,
    hilbert_idx: usize,
    adjusted_prev_period: f64,
) -> f64 {
    let hilbert_temp_real = A * input;
    let mut result = -vars.even[hilbert_idx];
    vars.even[hilbert_idx] = hilbert_temp_real;
    result += hilbert_temp_real;
    result -= vars.prev_even;
    vars.prev_even = B * vars.prev_input_even;
    result += vars.prev_even;
    vars.prev_input_even = input;
    result *= adjusted_prev_period;
    result
}

/// Perform the Hilbert transform for an odd bar.
/// Returns the transformed value.
#[inline(always)]
pub(crate) fn do_hilbert_odd(
    vars: &mut HilbertVars,
    input: f64,
    hilbert_idx: usize,
    adjusted_prev_period: f64,
) -> f64 {
    let hilbert_temp_real = A * input;
    let mut result = -vars.odd[hilbert_idx];
    vars.odd[hilbert_idx] = hilbert_temp_real;
    result += hilbert_temp_real;
    result -= vars.prev_odd;
    vars.prev_odd = B * vars.prev_input_odd;
    result += vars.prev_odd;
    vars.prev_input_odd = input;
    result *= adjusted_prev_period;
    result
}
