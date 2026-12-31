//! How `on_write` compares a value with the stored one: a lock by every digit, a formula as binary numbers (issue #1881).

use super::on_write;
use super::rules_tests::{calc, coll, num, ruled};
use crate::model::types::integer;
use crate::model::Field;
use serde_json::{json, Map, Value};

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// Does a write of `sent` pass the lock on `field`, which holds `stored`?
fn passes(field: Field, stored: &Value, sent: &Value) -> bool {
    let name = field.field.clone();
    let c = coll(vec![ruled(field, "readonly", "true", None, None)]);
    let of = |v: &Value| Map::from_iter([(name.clone(), v.clone())]);
    match on_write(&c, Some(&of(stored)), &of(sent), 0) {
        Ok(out) => {
            assert_eq!(out, of(sent));
            true
        }
        Err(e) => {
            assert_eq!(e.field_errors()[0].field, name);
            false
        }
    }
}

#[test]
fn a_locked_decimal_is_changed_when_any_digit_of_it_is() {
    // The closest test is `a_decimal_sent_back_as_a_number_is_not_a_change_to_a_locked_field` (`rules_tests.rs`, at its size
    // limit); its values are short enough for a binary number.
    let passes = |stored: Value, sent: Value| passes(num("price"), &stored, &sent);
    let long = "0.1234567890123456789";
    assert!(passes(json!(long), json!(long)));
    assert!(passes(json!(long), json!("0.12345678901234567890")));
    assert!(!passes(json!(long), json!("0.1234567890123456780")));
    // The sign counts too.
    assert!(!passes(json!("5"), json!("-5")) && !passes(json!("-5"), json!("5")));
    // A whole number past the 53 bits of a binary number.
    assert!(!passes(
        json!(9007199254740993_i64),
        json!(9007199254740992_i64)
    ));
    // A number that JSON prints with an exponent is held in every digit too (issue #1880).
    assert!(passes(json!("1000000000000000000000"), json!(1e21)));
    assert!(!passes(json!("1000000000000000000001"), json!(1e21)));
    // A number of more than 30 digits, which SQL can put into the column, is held in every digit too (issue #1910).
    let too_long = format!("1{}", "0".repeat(30));
    assert!(passes(json!(too_long), json!(1e30)));
    assert!(!passes(json!(too_long), json!(2e30)));
    let by_sql = format!("0.{}1", "1234567890".repeat(4));
    assert!(passes(json!(by_sql), json!(by_sql)));
    assert!(passes(json!(by_sql), json!(format!("{by_sql}0"))));
    assert!(!passes(json!(by_sql), json!(by_sql[..30])));
    // What is no plain number is the same only as the same text.
    assert!(passes(json!("NaN"), json!("NaN")));
    assert!(!passes(json!("10"), json!("1e1")));
}

#[test]
fn a_locked_whole_number_is_changed_when_the_value_written_would_be_another_one() {
    // The closest test is the one above; an integer field takes a text of more than 30 digits, which a decimal field refuses later.
    let serial = || Field::new("serial", integer::TYPE);
    let stored = json!(10_000_000_000_000_001_i64);
    let of_stored = |sent: Value| passes(serial(), &stored, &sent);
    assert!(of_stored(stored.clone()));
    assert!(of_stored(json!("10000000000000001")));
    assert!(!of_stored(json!(1e16)));
    assert!(!of_stored(json!("10000000000000000")));
    let zeros = "0".repeat(20);
    assert!(of_stored(json!(format!("{zeros}10000000000000001"))));
    assert!(!of_stored(json!(format!("{zeros}10000000000000000"))));
    // A large binary number can be another number than the one sent, so the field refuses it, whatever is stored (issue #2038).
    let sent = json!(1_152_921_504_606_847_000.0);
    assert!(crate::items::coerce("c", &serial(), sent.clone()).is_err());
    let held = json!(1_152_921_504_606_846_976_i64);
    assert!(!passes(serial(), &held, &sent));
    // A value the field cannot store is compared as it was sent.
    assert!(!passes(serial(), &held, &json!(0.5)));
}

#[test]
fn a_formula_value_is_compared_with_the_stored_one_as_a_binary_number() {
    // The closest test is `a_formula_is_written_when_its_value_moves_and_not_when_only_its_text_differs`; its values are whole numbers.
    let c = coll(vec![num("a"), calc("c", "a + 0")]);
    let digits = "0.1234567890123456789";
    let item = obj(json!({"a": digits, "c": digits}));
    let out = on_write(&c, Some(&item), &obj(json!({})), 0);
    assert_eq!(out, Ok(Map::new()));
}

#[test]
fn a_formula_of_a_whole_number_field_gives_every_result_that_fits_64_bits() {
    // The closest test is the one above; its field is a decimal, which takes a number of any size.
    let mut twice = calc("c", "a * 2");
    twice.field_type = integer::TYPE;
    let c = coll(vec![num("a"), twice.clone()]);
    let stored = |a: Value| {
        let out = on_write(&c, None, &obj(json!({ "a": a })), 0).unwrap_or_default();
        crate::items::coerce("c", &twice, out["c"].clone()).ok()
    };
    assert_eq!(stored(json!(1.25)), Some(json!(3)));
    // The result is the binary number itself, not the reading of digits that were sent, so it is kept past 2^53 (issue #2038).
    assert_eq!(stored(json!(1e16)), Some(json!(20_000_000_000_000_000_i64)));
    let half = 4_611_686_018_427_387_904_i64;
    assert_eq!(stored(json!(-half)), Some(json!(i64::MIN)));
    assert_eq!(stored(json!(half)), None);
    assert_eq!(stored(json!(-1e40)), None);
}
