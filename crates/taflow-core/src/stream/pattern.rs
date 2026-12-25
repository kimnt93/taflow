// Candlestick pattern recognition — 61 patterns
// Exact reimplementation of C TA-Lib's CandleAverage system
// Output: Vec<i32>, -100 = bearish, 0 = no signal, +100 = bullish

use crate::error::TaResult;
use crate::indicators::input_contract::check_lengths;

// ========== C TA-Lib Candle Setting System ==========

/// Range types used by candle settings
#[derive(Clone, Copy)]
pub(crate) enum RangeType {
    RealBody,
    HighLow,
    Shadows,
}

/// A candle setting definition matching C TA-Lib defaults
#[derive(Clone, Copy)]
pub(crate) struct CandleSetting {
    #[allow(dead_code)]
    pub(crate) range_type: RangeType,
    pub(crate) avg_period: usize,
    pub(crate) factor: f64,
}

// Default candle settings exactly matching C TA-Lib ta_common.c
pub(crate) const BODY_LONG: CandleSetting = CandleSetting {
    range_type: RangeType::RealBody,
    avg_period: 10,
    factor: 1.0,
};
#[allow(dead_code)]
pub(crate) const BODY_VERY_LONG: CandleSetting = CandleSetting {
    range_type: RangeType::RealBody,
    avg_period: 10,
    factor: 3.0,
};
pub(crate) const BODY_SHORT: CandleSetting = CandleSetting {
    range_type: RangeType::RealBody,
    avg_period: 10,
    factor: 1.0,
};
pub(crate) const BODY_DOJI: CandleSetting = CandleSetting {
    range_type: RangeType::HighLow,
    avg_period: 10,
    factor: 0.1,
};
pub(crate) const SHADOW_LONG: CandleSetting = CandleSetting {
    range_type: RangeType::RealBody,
    avg_period: 0,
    factor: 1.0,
};
pub(crate) const SHADOW_SHORT: CandleSetting = CandleSetting {
    range_type: RangeType::Shadows,
    avg_period: 10,
    factor: 1.0,
};
pub(crate) const SHADOW_VERY_SHORT: CandleSetting = CandleSetting {
    range_type: RangeType::HighLow,
    avg_period: 10,
    factor: 0.1,
};
pub(crate) const NEAR: CandleSetting = CandleSetting {
    range_type: RangeType::HighLow,
    avg_period: 5,
    factor: 0.2,
};
pub(crate) const FAR: CandleSetting = CandleSetting {
    range_type: RangeType::HighLow,
    avg_period: 5,
    factor: 0.6,
};
pub(crate) const EQUAL: CandleSetting = CandleSetting {
    range_type: RangeType::HighLow,
    avg_period: 5,
    factor: 0.05,
};

// ========== Helper Functions ==========

#[inline(always)]
pub(crate) fn real_body(open: f64, close: f64) -> f64 {
    (close - open).abs()
}

#[inline(always)]
pub(crate) fn upper_shadow(open: f64, high: f64, close: f64) -> f64 {
    high - open.max(close)
}

#[inline(always)]
pub(crate) fn lower_shadow(open: f64, low: f64, close: f64) -> f64 {
    open.min(close) - low
}

#[inline(always)]
pub(crate) fn candle_color(open: f64, close: f64) -> i32 {
    if close >= open {
        1
    } else {
        -1
    }
}

// ---- Range and average of a candle setting ----
// `append` and the bulk loops of each class keep their sums with the same ones:
// two orders of adding end in other last bits, and after a huge price in
// another number.

#[inline(always)]
pub(crate) fn cr_realbody_scalar(o: f64, c: f64) -> f64 {
    (c - o).abs()
}

#[inline(always)]
pub(crate) fn cr_highlow_scalar(h: f64, l: f64) -> f64 {
    h - l
}

#[inline(always)]
pub(crate) fn cr_shadows_scalar(o: f64, h: f64, l: f64, c: f64) -> f64 {
    (h - l) - (c - o).abs()
}

#[inline(always)]
pub(crate) fn ca_realbody_scalar(setting: CandleSetting, sum: f64, o: f64, c: f64) -> f64 {
    if setting.avg_period > 0 {
        setting.factor * (sum / setting.avg_period as f64)
    } else {
        setting.factor * (c - o).abs()
    }
}

#[inline(always)]
pub(crate) fn ca_highlow_scalar(setting: CandleSetting, sum: f64, h: f64, l: f64) -> f64 {
    if setting.avg_period > 0 {
        setting.factor * (sum / setting.avg_period as f64)
    } else {
        setting.factor * (h - l)
    }
}

#[inline(always)]
pub(crate) fn ca_shadows_scalar(
    setting: CandleSetting,
    sum: f64,
    o: f64,
    h: f64,
    l: f64,
    c: f64,
) -> f64 {
    if setting.avg_period > 0 {
        setting.factor * (sum / setting.avg_period as f64) / 2.0
    } else {
        setting.factor * ((h - l) - (c - o).abs()) / 2.0
    }
}

/// Tells whether `value` is at most `tolerance` away from `center`.
///
/// `value` is compared with `center + tolerance` and `center - tolerance`, as in
/// TA-Lib. On the last bit `(value - center).abs() <= tolerance` can decide
/// otherwise.
#[inline(always)]
pub(crate) fn is_near(value: f64, center: f64, tolerance: f64) -> bool {
    value <= center + tolerance && value >= center - tolerance
}

/// Scores how the body of `first` holds the body of `second`, each as its open
/// and its close, for the harami classes.
///
/// 100 when the second body is strictly inside, 80 when it is inside and an end
/// is equal, else 0. The sign is against the direction of the first body.
#[inline(always)]
pub(crate) fn containment_score(first: (f64, f64), second: (f64, f64)) -> i32 {
    let (top, bottom) = (first.0.max(first.1), first.0.min(first.1));
    let (inner_top, inner_bottom) = (second.0.max(second.1), second.0.min(second.1));
    let size = if inner_top < top && inner_bottom > bottom {
        100
    } else if inner_top <= top && inner_bottom >= bottom {
        80
    } else {
        0
    };
    -candle_color(first.0, first.1) * size
}

/// Validate OHLC arrays have same length
pub(crate) fn validate_ohlc(
    open: &[f64],
    high: &[f64],
    low: &[f64],
    close: &[f64],
) -> TaResult<usize> {
    let len = open.len();
    check_lengths(len, [high.len(), low.len(), close.len()])?;
    Ok(len)
}

// ========== Pattern Functions ==========

// ========== Two-candle patterns ==========

// ========== Three+ candle patterns ==========
