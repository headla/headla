//! Exact decimals: what is read, how it is written back, and sums, differences and order without a float.

use super::*;
use serde_json::json;

fn d(text: &str) -> Decimal {
    Decimal::parse(text).unwrap_or_else(|| panic!("{text} is not a decimal"))
}

#[test]
fn a_decimal_is_written_back_as_it_was_typed() {
    for text in [
        "19.99",
        "1234.50",
        "0.1",
        "0.30000000000000004",
        "-7",
        "0",
        "100.00",
    ] {
        assert_eq!(d(text).text(), text);
    }
    assert_eq!(d("+5.5").text(), "5.5");
    assert_eq!(
        d("007.10").text(),
        "7.10",
        "leading zeros go, trailing zeros stay"
    );
    assert_eq!(d(".5").text(), "0.5");
    assert_eq!(d("5.").text(), "5");
    assert_eq!(d("-0.00").text(), "0.00", "zero has no sign");
    assert_eq!(d(" 12.5 ").text(), "12.5");
}

#[test]
fn what_is_not_a_plain_decimal_is_refused() {
    for bad in [
        "", " ", "+", "-", ".", "1e3", "1E3", "NaN", "inf", "1,5", "1 000", "--1", "1.2.3", "0x10",
        "12a", "١٢",
    ] {
        assert_eq!(Decimal::parse(bad), None, "{bad:?}");
    }
    let digits = |n: usize| "9".repeat(n);
    assert!(Decimal::parse(&digits(MAX_DIGITS)).is_some());
    assert_eq!(Decimal::parse(&digits(MAX_DIGITS + 1)), None);
    assert!(Decimal::parse(&format!("{}.{}", digits(10), digits(20))).is_some());
    assert_eq!(
        Decimal::parse(&format!("{}.{}", digits(15), digits(16))),
        None
    );
}

#[test]
fn a_json_number_or_text_is_read_by_the_text_it_prints_as() {
    assert_eq!(
        Decimal::of_value(&json!(19.99)).map(|d| d.text()),
        Some("19.99".into())
    );
    assert_eq!(
        Decimal::of_value(&json!(5)).map(|d| d.text()),
        Some("5".into())
    );
    assert_eq!(
        Decimal::of_value(&json!("1234.50")).map(|d| d.text()),
        Some("1234.50".into())
    );
    // JSON prints a very small or very large number with an exponent (issue #1880); a text with one stays refused.
    for (number, plain) in [
        (json!(2e-6), "0.000002".to_string()),
        (json!(-1.25e-7), "-0.000000125".into()),
        (json!(1.5e17), "150000000000000000".into()),
        (json!(-1e21), format!("-1{}", "0".repeat(21))),
        (json!(1e29), format!("1{}", "0".repeat(29))),
        (json!(1e-29), format!("0.{}1", "0".repeat(28))),
        (json!(u64::MAX), u64::MAX.to_string()),
    ] {
        let read = Decimal::of_value(&number).map(|d| d.text());
        assert_eq!(read, Some(plain), "{number}");
    }
    for bad in [json!(1e30), json!(1e-30), json!(1e300), json!("2e-6")] {
        assert_eq!(Decimal::of_value(&bad), None, "{bad}");
    }
    for other in [json!(true), json!(null), json!([1]), json!({"a": 1})] {
        assert_eq!(Decimal::of_value(&other), None);
    }
}

#[test]
fn sums_and_differences_are_exact() {
    assert_eq!(
        d("0.1").plus(&d("0.2")).map(|d| d.text()),
        Some("0.3".into())
    );
    assert_eq!(
        d("19.99").plus(&d("1")).map(|d| d.text()),
        Some("20.99".into())
    );
    assert_eq!(
        d("20.99").minus(&d("1")).map(|d| d.text()),
        Some("19.99".into())
    );
    assert_eq!(
        d("999.99").plus(&d("0.01")).map(|d| d.text()),
        Some("1000.00".into())
    );
    assert_eq!(
        d("1").minus(&d("1.5")).map(|d| d.text()),
        Some("-0.5".into())
    );
    assert_eq!(
        d("-1").plus(&d("0.5")).map(|d| d.text()),
        Some("-0.5".into())
    );
    assert_eq!(
        d("-2.5").plus(&d("2.5")).map(|d| d.text()),
        Some("0.0".into())
    );
    assert_eq!(
        d("1234.5").plus(&d("1")).map(|d| d.text()),
        Some("1235.5".into())
    );
    assert_eq!(
        d("0.001").plus(&d("0.1")).map(|d| d.text()),
        Some("0.101".into()),
        "the longer scale wins"
    );
}

// The closest test is `sums_and_differences_are_exact`; it adds and takes away once, and this one takes away as many steps as fit.
#[test]
fn what_is_left_over_after_whole_steps_is_exact() {
    let left = |v: &str, step: &str| d(v).left_over(&d(step));
    for (v, step, want) in [
        ("42", "5", "2"),
        ("45", "5", "0"),
        ("7.4", "1", "0.4"),
        ("-7.5", "2", "1.5"),
        ("0.3", "0.1", "0"),
        ("0.35", "0.1", "0.05"),
        ("987654321", "10", "1"),
        ("99", "10", "9"),
        ("3", "7", "3"),
        ("0", "5", "0"),
        ("5", "0", "0"),
    ] {
        assert_eq!(left(v, step), d(want), "{v} in steps of {step}");
    }
}

#[test]
fn a_decimal_is_rounded_to_a_scale_half_away_from_zero_or_padded() {
    assert_eq!(d("1234.5").with_scale(2).text(), "1234.50");
    assert_eq!(d("1.005").with_scale(2).text(), "1.01");
    assert_eq!(d("1.004").with_scale(2).text(), "1.00");
    assert_eq!(d("-1.005").with_scale(2).text(), "-1.01");
    assert_eq!(d("9.995").with_scale(2).text(), "10.00");
    assert_eq!(d("2.5").with_scale(0).text(), "3");
    assert_eq!(d("0.4").with_scale(0).text(), "0");
    assert_eq!(d("-0.4").with_scale(0).text(), "0");
    assert_eq!(
        (d("19.99").scale(), d("5").scale(), d("1.50").scale()),
        (2, 0, 2)
    );
}

#[test]
fn decimals_are_ordered_by_value_not_by_text() {
    assert!(d("2") > d("1.99"));
    assert!(d("10") > d("9.9"));
    assert!(d("-1") < d("0"));
    assert!(d("-2") < d("-1.5"));
    assert_eq!(d("1.50").cmp(&d("1.5")), std::cmp::Ordering::Equal);
    assert_eq!(d("0.00"), d("-0"));
    assert!(d("0.30000000000000004") > d("0.3"));
}

#[test]
fn a_value_is_kept_inside_its_limits() {
    let (lo, hi) = (Some(d("0")), Some(d("100")));
    assert_eq!(d("150").clamped(lo.as_ref(), hi.as_ref()).text(), "100");
    assert_eq!(d("-3").clamped(lo.as_ref(), hi.as_ref()).text(), "0");
    assert_eq!(d("50.5").clamped(lo.as_ref(), hi.as_ref()).text(), "50.5");
    assert_eq!(d("5").clamped(None, None).text(), "5");
    // A value on a limit stays as it was typed.
    assert_eq!(d("0.0").clamped(lo.as_ref(), None).text(), "0.0");
    assert_eq!(d("100.0").clamped(None, hi.as_ref()).text(), "100.0");
}
