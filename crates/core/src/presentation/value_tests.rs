//! Tests of the values a control accepts: lists, scales, colours, limits, dates and code.

use super::support::{self, choices};
use super::*;
use crate::model::{Field, FieldType};
use serde_json::{json, Value};

fn with(t: FieldType, control: &str, options: Value) -> Field {
    support::with(t, Some(control), options)
}

#[test]
fn a_colour_is_hex_and_a_slider_stays_on_its_scale() {
    let color = with(FieldType::String, "color", Value::Null);
    assert!(check_value(&color, json!("#0e9f8e")).is_ok());
    assert!(check_value(&color, json!("red")).is_err());
    let slider = with(FieldType::Integer, "slider", json!({"min": 10, "max": 20}));
    assert!(check_value(&slider, json!(15)).is_ok());
    assert!(check_value(&slider, json!(9))
        .unwrap_err()
        .contains("at least"));
    assert!(check_value(&slider, json!(21))
        .unwrap_err()
        .contains("at most"));
    let text = with(FieldType::String, "text", json!({"max_length": 3}));
    assert!(check_value(&text, json!("abc")).is_ok() && check_value(&text, json!("abcd")).is_err());
}

#[test]
fn a_decimal_is_held_to_the_limits_exactly() {
    let price = with(FieldType::Float, "number", json!({"min": 0, "max": 19.99}));
    assert!(check_value(&price, json!("19.99")).is_ok());
    assert!(check_value(&price, json!("0.00")).is_ok());
    assert!(
        check_value(&price, json!("19.990")).is_ok(),
        "the same value with another scale"
    );
    assert!(check_value(&price, json!("19.991"))
        .unwrap_err()
        .contains("at most 19.99"));
    assert!(check_value(&price, json!("-0.01"))
        .unwrap_err()
        .contains("at least 0"));
    assert!(check_value(&price, json!(19.99)).is_ok());
}

#[test]
fn tags_and_several_choices_are_lists_of_words_without_repeats() {
    let tags = with(
        FieldType::Json,
        "tags",
        json!({"lowercase": true, "max_tags": 3}),
    );
    assert_eq!(
        check_value(&tags, json!([" Rust ", "rust", "Web"])).unwrap(),
        json!(["rust", "web"])
    );
    for bad in [
        json!("rust"),
        json!([1]),
        json!(["a", "b", "c", "d"]),
        json!([" "]),
    ] {
        assert!(check_value(&tags, bad.clone()).is_err(), "{bad}");
    }
    let many = with(FieldType::Json, "checkboxes", json!({"min": 1, "max": 2}));
    let many = choices(many, &["a", "b", "c"]);
    assert_eq!(
        check_value(&many, json!(["a", "a", "b"])).unwrap(),
        json!(["a", "b"])
    );
    assert!(check_value(&many, json!(["z"]))
        .unwrap_err()
        .contains("choices from: a, b, c"));
    assert!(check_value(&many, json!([]))
        .unwrap_err()
        .contains("at least 1"));
    assert!(check_value(&many, json!(["a", "b", "c"]))
        .unwrap_err()
        .contains("at most 2"));
    // A refusal lists 20 choices and counts the rest (issue #1754).
    let many = choices(many, &["a"; 1000]);
    assert!(check_value(&many, json!(["z"]))
        .unwrap_err()
        .ends_with("a, a and 980 more"));
}

#[test]
fn dates_and_times_stay_between_the_limits_and_json_code_has_to_parse() {
    let opts = json!({"min": "2026-01-01", "max": "2026-12-31"});
    let day = with(FieldType::DateTime, "date", opts);
    assert!(check_value(&day, json!("2026-06-01T00:00:00Z")).is_ok());
    assert!(check_value(&day, json!("2025-12-31"))
        .unwrap_err()
        .contains("before"));
    assert!(check_value(&day, json!("2027-01-01"))
        .unwrap_err()
        .contains("after"));
    let time = with(
        FieldType::DateTime,
        "time",
        json!({"min": "08:00", "max": "18:00"}),
    );
    assert!(check_value(&time, json!("1970-01-01T09:30:00Z")).is_ok());
    assert!(check_value(&time, json!("1970-01-01T19:00:00Z")).is_err());
    let code = with(FieldType::Text, "code", json!({"language": "json"}));
    assert!(check_value(&code, json!("{\"a\": 1}")).is_ok());
    assert!(check_value(&code, json!("{oops"))
        .unwrap_err()
        .contains("JSON"));
    let plain = Field::new("x", FieldType::Json);
    assert_eq!(
        check_value(&plain, json!({"any": [1]})).unwrap(),
        json!({"any": [1]})
    );
}
