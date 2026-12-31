//! Tests of calculated fields and form rules through `evaluate`, `on_write` and `check_collection`. Nothing else in the core
//! tests rules (the closest, `model/import_tests.rs`, only builds collections), so these stand alone; the collection is built
//! the way it does.

use super::{check_change, evaluate, on_write, Rule};
use crate::model::types::{boolean, float, string};
use crate::model::{Collection, Field};
use serde_json::{json, Map, Value};

pub(super) fn num(name: &str) -> Field {
    Field::new(name, float::TYPE)
}

pub(super) fn calc(name: &str, formula: &str) -> Field {
    let mut f = num(name);
    f.formula = Some(formula.into());
    f
}

pub(super) fn ruled(
    mut f: Field,
    action: &str,
    when: &str,
    value: Option<&str>,
    message: Option<&str>,
) -> Field {
    f.rules.push(Rule {
        action: action.into(),
        when: when.into(),
        value: value.map(Into::into),
        message: message.map(Into::into),
    });
    f
}

pub(super) fn coll(fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key()];
    all.extend(fields);
    Collection {
        collection: "orders".into(),
        fields: all,
        ..Default::default()
    }
}

pub(super) fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn refused(c: &Collection, stored: Option<Value>, sent: Value) -> Vec<(String, String)> {
    let stored = stored.map(obj);
    match on_write(c, stored.as_ref(), &obj(sent), 0) {
        Err(e) => e
            .field_errors()
            .into_iter()
            .map(|f| (f.field, f.message))
            .collect(),
        Ok(out) => vec![("ok".into(), Value::Object(out).to_string())],
    }
}

/// The field that refuses a change of the fields `changed`.
pub(super) fn refused_field(c: &Collection, changed: &[&str]) -> Option<String> {
    let bad = check_change(c, changed).err()?.field_errors();
    bad.into_iter().next().map(|f| f.field)
}

#[test]
fn a_calculated_field_is_worked_out_and_a_client_value_is_ignored() {
    let c = coll(vec![num("a"), num("b"), calc("c", "a + b")]);
    let out = on_write(&c, None, &obj(json!({"a": 1, "b": 4, "c": 99})), 0).unwrap_or_default();
    assert_eq!(Value::Object(out), json!({"a": 1, "b": 4, "c": 5}));
}

#[test]
fn a_number_that_arrives_as_text_is_still_a_number() {
    let c = coll(vec![num("a"), num("b"), calc("c", "a + b")]);
    let stored = obj(json!({"a": "1", "b": "4.5", "c": "5.5"}));
    let out = on_write(&c, Some(&stored), &obj(json!({"b": "10"})), 0).unwrap_or_default();
    assert_eq!(Value::Object(out), json!({"b": "10", "c": 11}));
}

#[test]
fn an_update_recalculates_from_the_stored_values_and_writes_only_a_change() {
    let c = coll(vec![num("a"), num("b"), calc("c", "a + b")]);
    let stored = obj(json!({"a": 1, "b": 4, "c": 5}));
    let same = on_write(&c, Some(&stored), &obj(json!({"c": 7})), 0).unwrap_or_default();
    assert_eq!(Value::Object(same), json!({}));
    let moved = on_write(&c, Some(&stored), &obj(json!({"b": 10})), 0).unwrap_or_default();
    assert_eq!(Value::Object(moved), json!({"b": 10, "c": 11}));
}

#[test]
fn a_formula_may_read_another_formula_whatever_the_order_of_the_fields() {
    let c = coll(vec![calc("d", "c * 2"), calc("c", "a + 1"), num("a")]);
    let form = evaluate(&c, &obj(json!({"a": 1})), 0);
    assert_eq!(form.values.get("d"), Some(&json!(4)));
}

#[test]
fn required_when_refuses_only_while_the_condition_holds() {
    let kind = Field::new("type", string::TYPE);
    let end = ruled(
        Field::new("end_date", string::TYPE),
        "required",
        "type == 'event'",
        None,
        None,
    );
    let c = coll(vec![kind, end]);
    assert_eq!(
        refused(&c, None, json!({"type": "event"})),
        [(
            "end_date".to_string(),
            "End date is required here.".to_string()
        )]
    );
    assert_eq!(
        refused(&c, None, json!({"type": "event", "end_date": " "})).len(),
        1
    );
    assert_eq!(
        refused(&c, None, json!({"type": "event", "end_date": "2026-01-02"}))[0].0,
        "ok"
    );
    assert_eq!(refused(&c, None, json!({"type": "post"}))[0].0, "ok");
}

#[test]
fn readonly_when_refuses_a_change_but_accepts_the_same_value() {
    let status = Field::new("status", string::TYPE);
    let price = ruled(
        num("price"),
        "readonly",
        "status == 'published'",
        None,
        None,
    );
    let c = coll(vec![status, price]);
    let stored = Some(json!({"status": "published", "price": 10}));
    assert_eq!(
        refused(&c, stored.clone(), json!({"price": 12})),
        [(
            "price".to_string(),
            "Price is locked and cannot be changed right now.".to_string()
        )]
    );
    assert_eq!(refused(&c, stored.clone(), json!({"price": 10}))[0].0, "ok");
    // A new item has no value to protect.
    assert_eq!(
        refused(&c, None, json!({"status": "published", "price": 12}))[0].0,
        "ok"
    );
    assert_eq!(
        refused(
            &c,
            Some(json!({"status": "draft", "price": 10})),
            json!({"price": 12})
        )[0]
        .0,
        "ok"
    );
    // The lock is judged on the stored item: unlocking and changing in one write is refused.
    assert_eq!(
        refused(&c, stored, json!({"status": "draft", "price": 12}))[0].0,
        "price"
    );
}

#[test]
fn set_a_value_when_overrides_what_the_client_sent() {
    let total = num("total");
    let shipping = ruled(num("shipping"), "set", "total > 100", Some("0"), None);
    let c = coll(vec![total, shipping]);
    let big = on_write(&c, None, &obj(json!({"total": 150, "shipping": 9})), 0).unwrap_or_default();
    assert_eq!(Value::Object(big), json!({"total": 150, "shipping": 0}));
    let small =
        on_write(&c, None, &obj(json!({"total": 50, "shipping": 9})), 0).unwrap_or_default();
    assert_eq!(Value::Object(small), json!({"total": 50, "shipping": 9}));
}

#[test]
fn a_set_value_feeds_a_formula() {
    let shipping = ruled(num("shipping"), "set", "total > 100", Some("0"), None);
    let c = coll(vec![
        num("total"),
        shipping,
        calc("grand", "total + shipping"),
    ]);
    let out = on_write(&c, None, &obj(json!({"total": 150, "shipping": 9})), 0).unwrap_or_default();
    assert_eq!(out.get("grand"), Some(&json!(150)));
}

#[test]
fn valid_across_fields_says_its_message_and_passes_when_a_date_is_missing() {
    let end = ruled(
        Field::new("end_date", string::TYPE),
        "valid",
        "end_date >= start_date",
        None,
        Some("The end cannot be before the start."),
    );
    let c = coll(vec![Field::new("start_date", string::TYPE), end]);
    let bad = json!({"start_date": "2026-02-01", "end_date": "2026-01-01"});
    assert_eq!(
        refused(&c, None, bad),
        [(
            "end_date".to_string(),
            "The end cannot be before the start.".to_string()
        )]
    );
    assert_eq!(
        refused(
            &c,
            None,
            json!({"start_date": "2026-01-01", "end_date": "2026-02-01"})
        )[0]
        .0,
        "ok"
    );
    assert_eq!(
        refused(&c, None, json!({"start_date": "2026-01-01"}))[0].0,
        "ok"
    );
}

#[test]
fn show_hides_a_field_in_the_form_and_the_server_does_not_mind() {
    let code = ruled(
        Field::new("discount_code", string::TYPE),
        "show",
        "has_discount",
        None,
        None,
    );
    let c = coll(vec![Field::new("has_discount", boolean::TYPE), code]);
    assert!(evaluate(&c, &obj(json!({"has_discount": false})), 0)
        .hidden
        .contains("discount_code"));
    assert!(evaluate(&c, &obj(json!({"has_discount": true})), 0)
        .hidden
        .is_empty());
    assert_eq!(
        refused(
            &c,
            None,
            json!({"has_discount": false, "discount_code": "X"})
        )[0]
        .0,
        "ok"
    );
}

#[test]
fn a_collection_without_formulas_or_rules_passes_the_payload_through() {
    let c = coll(vec![num("a")]);
    assert_eq!(
        refused(&c, None, json!({"a": 1})),
        [("ok".to_string(), "{\"a\":1}".to_string())]
    );
}

#[test]
fn a_decimal_sent_back_as_a_number_is_not_a_change_to_a_locked_field() {
    let price = ruled(num("price"), "readonly", "true", None, None);
    let c = coll(vec![price]);
    let stored = Some(json!({"price": "10"}));
    assert_eq!(refused(&c, stored.clone(), json!({"price": 10}))[0].0, "ok");
    assert_eq!(
        refused(&c, stored.clone(), json!({"price": 10.0}))[0].0,
        "ok"
    );
    assert_eq!(refused(&c, stored, json!({"price": 11}))[0].0, "price");
}

// Extends the test above: the same lock on a text field, where "1" and "1.0" are different values.
#[test]
fn a_locked_text_is_compared_as_text_not_as_a_number() {
    let code = ruled(
        Field::new("code", string::TYPE),
        "readonly",
        "true",
        None,
        None,
    );
    let c = coll(vec![code]);
    let stored = Some(json!({"code": "1"}));
    assert_eq!(
        refused(&c, stored.clone(), json!({"code": "1.0"}))[0].0,
        "code"
    );
    assert_eq!(
        refused(&c, stored.clone(), json!({"code": "1e0"}))[0].0,
        "code"
    );
    assert_eq!(refused(&c, stored, json!({"code": "1"}))[0].0, "ok");
}
