use super::input_contract::{
    check_computed_size, check_float, check_lengths, check_size, Infinities, LARGEST_SIZE,
    LARGEST_TOTAL,
};
use crate::error::TaError;

fn text<T: std::fmt::Debug>(answer: Result<T, TaError>) -> String {
    answer.unwrap_err().to_string()
}

#[test]
fn lengths_must_all_be_the_expected_one() {
    assert_eq!(check_lengths(100, [100, 100]), Ok(()));
    let mismatch = |got| Err(TaError::LengthMismatch { expected: 100, got });
    assert_eq!(check_lengths(100, [60, 100]), mismatch(60));
    assert_eq!(check_lengths(100, [100, 101]), mismatch(101));
    assert_eq!(check_lengths(100, [0, 60]), mismatch(0));
}

#[test]
fn a_size_has_a_limit_of_two_to_the_24() {
    assert_eq!(LARGEST_SIZE, 16_777_216);
    assert_eq!(check_size("period", LARGEST_SIZE), Ok(()));
    assert_eq!(
        text(check_size("period", LARGEST_SIZE + 1)),
        "invalid parameter: period = 16777217 (must be <= 16777216)"
    );
}

/// The states at this limit take about 1 GB, so no test builds one.
#[test]
fn a_total_has_a_limit_of_two_to_the_27() {
    assert_eq!(LARGEST_TOTAL, 134_217_728);
    let check = |total| check_computed_size("lag", 7, "must be smaller", total, LARGEST_TOTAL);
    assert_eq!(check(Some(LARGEST_TOTAL)), Ok(LARGEST_TOTAL));
    for total in [Some(LARGEST_TOTAL + 1), None] {
        assert_eq!(
            text(check(total)),
            "invalid parameter: lag = 7 (must be smaller)"
        );
    }
    // VariablePeriodMovingAverage(1, 16383), RollingCointegration with 11,584 lags
    // and RollingGrangerCausality with a lag of 5,792 are the largest.
    let periods = |most: usize| Some(most * (most + 1) / 2);
    let square = |side: usize| Some(side * side);
    for accepted in [periods(16_383), square(11_584 + 1), square(2 * 5_792 + 1)] {
        assert!(check(accepted).is_ok(), "{accepted:?}");
    }
    for refused in [periods(16_384), square(11_585 + 1), square(2 * 5_793 + 1)] {
        assert!(check(refused).is_err(), "{refused:?}");
    }
}

#[test]
fn a_float_is_not_nan_and_an_infinity_only_where_it_is_taken() {
    let accepted = |infinities| {
        [
            f64::NEG_INFINITY,
            -1e300,
            0.0,
            1e300,
            f64::INFINITY,
            f64::NAN,
        ]
        .map(|value| check_float("scale", value, infinities).is_ok())
    };
    assert_eq!(
        accepted(Infinities::Refused),
        [false, true, true, true, false, false]
    );
    assert_eq!(
        accepted(Infinities::Positive),
        [false, true, true, true, true, false]
    );
    assert_eq!(
        accepted(Infinities::Both),
        [true, true, true, true, true, false]
    );
    assert_eq!(
        text(check_float("scale", f64::NAN, Infinities::Both)),
        "invalid parameter: scale = NaN (must not be NaN)"
    );
}
