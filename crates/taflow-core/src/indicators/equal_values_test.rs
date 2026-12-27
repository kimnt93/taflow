use super::equal_values::all_equal;

#[test]
fn one_other_value_is_enough() {
    let is_equal = |values: &[f64]| all_equal(values.iter().copied());
    assert!(is_equal(&[5.0, 5.0, 5.0]));
    assert!(is_equal(&[0.0, -0.0]));
    assert!(!is_equal(&[5.0, 5.0, 6.0]));
    assert!(!is_equal(&[6.0, 5.0, 5.0]));
    assert!(!is_equal(&[f64::NAN, f64::NAN]));
}
