//! Tests of the check and conversion of one incoming value for a field (`value.rs`).

use super::*;
use crate::model::FieldType;

fn field(name: &str, t: FieldType) -> Field {
    Field::new(name, t)
}

fn message(r: ApiResult<Value>) -> String {
    match r {
        Err(e @ (ApiError::FailedValidation(_) | ApiError::Invalid(_))) => e.public_message(),
        other => format!("{other:?}"),
    }
}

#[test]
fn whole_numbers_accept_numbers_and_numeric_text() {
    let f = field("views", FieldType::Integer);
    assert_eq!(coerce("a", &f, json!(12)).ok(), Some(json!(12)));
    assert_eq!(coerce("a", &f, json!("  7 ")).ok(), Some(json!(7)));
    assert_eq!(coerce("a", &f, json!(3.0)).ok(), Some(json!(3)));
    assert_eq!(
        message(coerce("articles", &f, json!(2.5))),
        "Value for field \"views\" in collection \"articles\" must be a whole number."
    );
    assert!(coerce("a", &f, json!("seven")).is_err());
    let read = |n: &str| whole_number(&serde_json::from_str(n).unwrap());
    assert_eq!(read("9223372036854775807"), Some(i64::MAX));
    assert_eq!(read("-9223372036854775808"), Some(i64::MIN));
    // Past the range of `i64`. The last one is read as the binary number -2^63, which is not the number that was sent (issue #2015).
    for past in [
        "1e40",
        "-1e40",
        "9223372036854775808",
        "-9223372036854775809",
    ] {
        assert_eq!(read(past), None, "{past}");
    }
    // With a point or an exponent a number is read as the nearest binary one. That is the number sent up to 2^53; 2^53 + 1 is read as 2^53,
    // so there is a limit (issues #2038 and #2055).
    let limit = 1_i64 << 53;
    for past in [
        "9007199254740992.0",
        "-9007199254740992.0",
        "9007199254740993.0",
        "1e16",
    ] {
        assert_eq!(read(past), None, "{past}");
    }
    for power in [40, 50, 51, 52, 53, 54] {
        for sent in (1_i64 << power) - 500..(1_i64 << power) + 500 {
            assert_eq!(read(&sent.to_string()), Some(sent));
            let pointed = read(&format!("{sent}.0"));
            assert_eq!(pointed, (sent < limit).then_some(sent), "{sent}.0");
            let negative = read(&format!("-{sent}.0"));
            assert_eq!(negative, (sent < limit).then_some(-sent), "-{sent}.0");
        }
    }
    // A link to a number collection reads its key as a whole number too; a link to UUID keys takes a UUID (issue #509).
    let mut link = field("author", FieldType::M2o);
    use crate::model::key_kinds::{number, text, uuid};
    link.related_key = Some(number::kind());
    assert_eq!(coerce("a", &link, json!(3.0)).ok(), Some(json!(3)));
    link.related_key = Some(uuid::kind());
    let u = "8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60";
    assert_eq!(coerce("a", &link, json!(u)).ok(), Some(json!(u)));
    // A link to a text collection takes a text key and nothing else.
    link.related_key = Some(text::kind());
    assert_eq!(coerce("a", &link, json!("acme")).ok(), Some(json!("acme")));
    assert!(coerce("a", &link, json!("a b")).is_err() && coerce("a", &link, json!(3)).is_err());
}

#[test]
fn required_fields_refuse_null_and_blank_text() {
    let mut f = field("title", FieldType::String);
    f.required = true;
    assert!(message(coerce("a", &f, Value::Null)).ends_with("can't be null."));
    assert!(message(coerce("a", &f, json!("   "))).ends_with("can't be empty."));
    assert_eq!(coerce("a", &f, json!(5)).ok(), Some(json!("5")));
    assert_eq!(coerce("a", &f, json!("x")).ok(), Some(json!("x")));
    assert_eq!(coerce("a", &f, json!(true)).ok(), Some(json!("true")));
    f.required = false;
    assert_eq!(coerce("a", &f, Value::Null).ok(), Some(Value::Null));
}

#[test]
fn choices_booleans_dates_and_uuids() {
    let mut status = field("status", FieldType::String);
    status.choices = vec!["draft".into(), "published".into()];
    assert!(coerce("a", &status, json!("draft")).is_ok());
    assert!(
        message(coerce("a", &status, json!("gone"))).ends_with("must be one of: draft, published.")
    );
    status.choices.push("k".repeat(1_000_000));
    assert!(message(coerce("a", &status, json!("gone"))).len() < 200);
    // A long list is told by its first 20 choices and how many more there are (issue #1754).
    status.choices = (1..=1000).map(|n| format!("c{n}")).collect();
    assert!(message(coerce("a", &status, json!("gone")))
        .ends_with("must be one of: c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11, c12, c13, c14, c15, c16, c17, c18, c19, c20 and 980 more."));
    let b = field("featured", FieldType::Boolean);
    assert_eq!(coerce("a", &b, json!("1")).ok(), Some(json!(true)));
    assert_eq!(coerce("a", &b, json!(0)).ok(), Some(json!(false)));
    assert_eq!(coerce("a", &b, json!(1)).ok(), Some(json!(true)));
    assert_eq!(coerce("a", &b, json!(true)).ok(), Some(json!(true)));
    assert_eq!(coerce("a", &b, json!("false")).ok(), Some(json!(false)));
    assert_eq!(coerce("a", &b, json!("0")).ok(), Some(json!(false)));
    assert!(coerce("a", &b, json!(2)).is_err());
    assert!(coerce("a", &b, json!("yes")).is_err());
    let d = field("published_on", FieldType::DateTime);
    assert!(coerce("a", &d, json!("2026-09-02T09:00:00Z")).is_ok());
    // Read to its end, not only its first ten letters (issue #1411); the forms are in `time/stamp_tests.rs`.
    for wrong in ["next tuesday", "2026-13-45", "2026-01-31 garbage"] {
        assert!(message(coerce("a", &d, json!(wrong))).contains("must be a date like"));
    }
    let u = field("user_id", FieldType::Uuid);
    assert!(coerce("a", &u, json!("8f14e45f-ceea-467f-a0e6-1b2c3d4e5f60")).is_ok());
    assert!(message(coerce("a", &u, json!("x"))).ends_with("must be a UUID."));
    assert!(coerce("a", &u, json!(5)).is_err() && coerce("a", &u, json!(true)).is_err());
    let fl = field("score", FieldType::Float);
    assert_eq!(coerce("a", &fl, json!("2.5")).ok(), Some(json!("2.5")));
}

#[test]
fn a_decimal_keeps_the_digits_it_was_given_and_is_answered_as_text() {
    let f = field("price", FieldType::Float);
    let kept = |v: Value| coerce("shop", &f, v).ok();
    assert_eq!(kept(json!(19.99)), Some(json!("19.99")));
    assert_eq!(kept(json!("1234.50")), Some(json!("1234.50")));
    assert_eq!(kept(json!(" 7.10 ")), Some(json!("7.10")));
    assert_eq!(kept(json!(0.1)), Some(json!("0.1")));
    assert_eq!(
        kept(json!(0.30000000000000004)),
        Some(json!("0.30000000000000004"))
    );
    assert_eq!(kept(json!(5)), Some(json!("5")));
    assert_eq!(kept(json!(0.000001)), Some(json!("0.000001")));
    assert_eq!(kept(json!("+3.0")), Some(json!("3.0")));
    assert_eq!(kept(json!("-0.50")), Some(json!("-0.50")));
    assert_eq!(
        kept(json!("123456789012345678.123456789")),
        Some(json!("123456789012345678.123456789"))
    );
    // A JSON number is read as the nearest binary one, not as one beside it (issue #2055).
    let read = |n: &str| kept(serde_json::from_str(n).unwrap());
    for sent in [
        "123456789012345.25",
        "0.12345678901234577",
        "-98765432109876.55",
    ] {
        assert_eq!(read(sent), Some(json!(sent)), "{sent}");
    }
    // So every number a program holds in 64 bits is kept with the digits it prints: 20,000 of them, spread over 0 to 10^15.
    let mut x = 0.5_f64;
    for _ in 0..20_000 {
        x = (x * 1_103.515_245 + 0.123_45) % 1e15;
        let sent = Decimal::of_value(&json!(x)).unwrap().text();
        assert_eq!(read(&json!(x).to_string()), Some(json!(sent)), "{x}");
    }
}

#[test]
fn what_is_not_a_plain_decimal_is_refused_with_the_field_named() {
    let f = field("price", FieldType::Float);
    for bad in [
        json!("abc"),
        json!("1e3"),
        json!("1,5"),
        json!(true),
        json!(1e30),
        json!([1.5]),
        json!("9".repeat(31)),
    ] {
        let said = message(coerce("shop", &f, bad.clone()));
        assert_eq!(
            said,
            "Value for field \"price\" in collection \"shop\" must be a decimal number with at most 30 digits.",
            "{bad}"
        );
    }
}

#[test]
fn defaults_are_checked_without_required() {
    let mut f = field("views", FieldType::Integer);
    f.required = true;
    assert!(check_default("a", &f).is_ok());
    f.default_value = json!("lots");
    assert!(check_default("a", &f).is_err());
    let mut title = field("title", FieldType::String);
    title.required = true;
    title.default_value = json!("");
    assert!(check_default("a", &title).is_ok());
}
