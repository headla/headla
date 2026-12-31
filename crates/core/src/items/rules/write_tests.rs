//! What `on_write` writes for an update: only the fields whose value a formula or an applying `set` rule really moves. A column
//! the caller may not update must not appear in the payload because a rule exists (the permission is checked on what the client
//! sent, so a rule that always wrote its field would write around it), and a revision lists only what changed.
//!
//! Closest existing test: `an_update_recalculates_from_the_stored_values_and_writes_only_a_change` in `rules_tests.rs`. It cannot
//! be extended: that file is at its size limit, and it uses stored numbers, while these cases use the text a float is stored as.
//! The refusal tests (`a_failing_*`, `a_formula_result_*`) follow `readonly_when_refuses_a_change_but_accepts_the_same_value`
//! in `rules_tests.rs`; they cannot extend it because they need a stored text field and a fixed-sentence assertion.

use super::rules_tests::{calc, coll, num, ruled};
use super::{on_write, on_write_with_links};
use crate::model::types::{boolean, date_time, json as json_type, o2m, string};
use crate::model::Field;
use serde_json::{json, Map, Value};

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// Floats are stored as text, so every stored value here is text, as the API answers them.
fn shop() -> crate::model::Collection {
    let shipping = ruled(num("shipping"), "set", "total > 100", Some("0"), None);
    coll(vec![
        num("a"),
        num("b"),
        calc("c", "a + b"),
        num("total"),
        shipping,
        Field::new("note", string::TYPE),
    ])
}

fn stored() -> Map<String, Value> {
    obj(json!({"a": "1", "b": "4", "c": "5", "total": "150", "shipping": "0", "note": "n"}))
}

#[test]
fn an_update_that_changes_no_field_writes_no_rule_or_calculated_column() {
    let out = on_write(&shop(), Some(&stored()), &obj(json!({})), 0).unwrap_or_default();
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn a_column_a_rule_would_write_stays_out_of_an_update_of_another_field() {
    let out = on_write(&shop(), Some(&stored()), &obj(json!({"note": "m"})), 0).unwrap_or_default();
    assert_eq!(Value::Object(out), json!({"note": "m"}));
}

#[test]
fn a_set_rule_whose_condition_is_false_writes_nothing() {
    let mut item = stored();
    item.insert("total".into(), json!("50"));
    item.insert("shipping".into(), json!("9"));
    let out = on_write(&shop(), Some(&item), &obj(json!({"total": 60})), 0).unwrap_or_default();
    assert_eq!(Value::Object(out), json!({"total": 60}));
}

#[test]
fn a_set_rule_that_applies_writes_its_value_when_it_differs() {
    let mut item = stored();
    item.insert("shipping".into(), json!("9"));
    let out = on_write(&shop(), Some(&item), &obj(json!({})), 0).unwrap_or_default();
    assert_eq!(Value::Object(out), json!({"shipping": 0}));
}

#[test]
fn a_formula_is_written_when_its_value_moves_and_not_when_only_its_text_differs() {
    let out = on_write(&shop(), Some(&stored()), &obj(json!({"a": 2})), 0).unwrap_or_default();
    assert_eq!(Value::Object(out), json!({"a": 2, "c": 6}));
}

fn refusal(c: &crate::model::Collection, item: &Map<String, Value>) -> Vec<String> {
    match on_write(c, Some(item), &obj(json!({})), 0) {
        Err(e) => e.field_errors().into_iter().map(|f| f.message).collect(),
        Ok(out) => vec![format!("ok {out:?}")],
    }
}

#[test]
fn a_failing_formula_says_a_fixed_sentence_and_never_a_stored_value() {
    let c = coll(vec![
        num("a"),
        Field::new("secret", string::TYPE),
        calc("c", "a + secret"),
    ]);
    let item = obj(json!({"a": "1", "secret": "TOPSECRET-42", "c": "0"}));
    let said = refusal(&c, &item);
    assert_eq!(said, vec![super::write::CANNOT_WORK_OUT.to_string()]);
    assert!(!said.concat().contains("TOPSECRET"), "{said:?}");
}

#[test]
fn a_formula_result_over_the_byte_cap_is_refused_with_the_fixed_sentence() {
    let args = vec!["note"; 15].join(", ");
    let mut text = Field::new("big", string::TYPE);
    text.formula = Some(format!("concat({args})"));
    let c = coll(vec![Field::new("note", string::TYPE), text]);
    let item = obj(json!({"note": "x".repeat(5000), "big": ""}));
    assert_eq!(
        refusal(&c, &item),
        vec![super::write::CANNOT_WORK_OUT.to_string()]
    );
}

#[test]
fn a_set_rule_value_equal_to_the_stored_one_still_beats_the_client_value() {
    let out =
        on_write(&shop(), Some(&stored()), &obj(json!({"shipping": 9})), 0).unwrap_or_default();
    assert!(out.is_empty(), "{out:?}");
}

#[test]
fn a_locked_field_without_a_column_takes_only_links_the_caller_says_are_kept() {
    // The closest test is `readonly_when_refuses_a_change_but_accepts_the_same_value` (rules_tests, at its size limit); its field has a
    // column, so the stored item holds the value that is compared.
    let lock = |f| ruled(f, "readonly", "a > 0", None, None);
    let c = coll(vec![num("a"), lock(Field::new("lines", o2m::TYPE))]);
    let item = obj(json!({"a": "1"}));
    let write = |stored, kept: &[String], sent: Value| {
        on_write_with_links(&c, (stored, kept), &obj(sent), 0)
            .map(Value::Object)
            .map_err(|e| e.field_errors().into_iter().map(|f| f.field).collect())
    };
    let kept = ["lines".to_string()];
    let refused: Result<Value, Vec<String>> = Err(vec!["lines".into()]);
    for sent in [json!([1]), json!([]), json!(null)] {
        let sent = json!({ "lines": sent });
        assert_eq!(write(Some(&item), &[], sent.clone()), refused, "{sent}");
        assert_eq!(write(Some(&item), &kept, sent.clone()), Ok(sent.clone()));
        assert_eq!(write(None, &[], sent.clone()), Ok(sent), "a new item");
    }
    let other = json!({"a": 2});
    assert_eq!(write(Some(&item), &[], other.clone()), Ok(other));
}

#[test]
fn a_required_text_of_only_spaces_is_refused() {
    // The closest test is the one above; it writes a value, and no test of a required field uses a text.
    let note = ruled(
        Field::new("note", string::TYPE),
        "required",
        "true",
        None,
        None,
    );
    let c = coll(vec![note]);
    let said = |text: &str| {
        on_write(&c, None, &obj(json!({ "note": text })), 0)
            .map_err(|e| e.field_errors().into_iter().map(|f| f.field).collect())
    };
    assert_eq!(said("  "), Err(vec!["note".to_string()]));
    assert_eq!(said("n"), Ok(obj(json!({"note": "n"}))));
}

#[test]
fn a_formula_of_a_new_item_reads_the_default_of_a_field_that_was_not_sent() {
    // The closest test is `a_formula_is_written_when_its_value_moves_and_not_when_only_its_text_differs`; it updates a stored item.
    let mut a = num("a");
    a.default_value = json!(5);
    let c = coll(vec![a, calc("c", "a + 1")]);
    assert_eq!(
        on_write(&c, None, &obj(json!({})), 0),
        Ok(obj(json!({"c": 6})))
    );
}

#[test]
fn a_valid_rule_with_an_error_of_its_own_does_not_pass_because_another_field_is_empty() {
    // The closest test, `valid_across_fields_says_its_message_and_passes_when_a_date_is_missing`, is in a file at its size limit.
    let end = ruled(
        num("a"),
        "valid",
        "upper(a) == 'X' && b == null",
        None,
        None,
    );
    let c = coll(vec![end, num("b")]);
    let said = refusal(&c, &obj(json!({"a": "1", "b": null})));
    assert_eq!(said, vec![super::write::CANNOT_WORK_OUT.to_string()]);

    // An empty field that guards the failing side is the cause: a no in it would skip that side (issue #1300).
    let guard = "has_qty && round(price / qty, 2) > 5";
    let price = ruled(num("price"), "valid", guard, None, None);
    let c = coll(vec![
        price,
        num("qty"),
        Field::new("has_qty", boolean::TYPE),
    ]);
    let item = |has_qty: Value| obj(json!({"price": "9", "qty": "0", "has_qty": has_qty}));
    assert_eq!(refusal(&c, &item(json!(null))), vec!["ok {}"]);
    assert_eq!(
        refusal(&c, &item(json!(true))),
        vec![super::write::CANNOT_WORK_OUT.to_string()]
    );
}

#[test]
fn an_empty_json_field_can_hold_a_list_so_a_formula_that_needs_one_is_empty() {
    // The closest test is `a_formula_with_empty_fields_of_two_kinds_is_empty_and_an_error_of_its_own_is_refused` below; it is near 50
    // lines and its fields hold one kind of value each, while a json field holds any.
    let scores = Field::new("scores", json_type::TYPE);
    let formula = "a > 5 ? max(coalesce(scores, [])) : 0";
    let c = coll(vec![num("a"), scores, calc("c", formula)]);
    assert_eq!(super::check_collection(&c), Ok(()));
    let other = calc("c", "concat(scores, 'x') + upper(a)");
    let wrong = coll(vec![num("a"), Field::new("scores", json_type::TYPE), other]);
    let refused = super::check_collection(&wrong).is_err();
    assert!(
        refused,
        "a json field does not hide an error of another field"
    );
    let c_of = |a: i64, scores: Value| {
        let sent = obj(json!({"a": a, "scores": scores}));
        on_write(&c, None, &sent, 0).map(|out| out.get("c").cloned())
    };
    assert_eq!(c_of(6, json!(null)), Ok(None), "empty, so not written");
    assert_eq!(c_of(6, json!([1, 2])), Ok(Some(json!(2))));
    assert_eq!(c_of(1, json!(null)), Ok(Some(json!(0))));
    assert!(c_of(6, json!([])).is_err(), "an empty list has no largest");
}

#[test]
fn a_formula_with_empty_fields_of_two_kinds_is_empty_and_an_error_of_its_own_is_refused() {
    // The closest test is the one above; it has one empty field, and the kind of a field shows only with two or with a default.
    let c = |formula: &str| {
        let day = |name: &str| Field::new(name, date_time::TYPE);
        let word = Field::new("word", string::TYPE);
        coll(vec![
            day("end"),
            day("day"),
            num("n"),
            word,
            calc("c", formula),
        ])
    };
    let item = obj(json!({"end": "2026-01-02", "day": null, "n": null, "word": "soon", "c": null}));
    let start = "hours_between(end, concat(day, 'T0', n, ':00:00+00:00'))";
    assert_eq!(
        on_write(&c(start), Some(&item), &obj(json!({})), 0),
        Ok(obj(json!({})))
    );
    // With a number in `n` it would still add a number to a text.
    let said = refusal(&c("coalesce(n, 0) + word"), &item);
    assert_eq!(said, vec![super::write::CANNOT_WORK_OUT.to_string()]);
}

#[test]
fn a_refusal_of_a_rule_cuts_the_title_of_its_field() {
    // Issue #1794. The closest tests are the ones of each rule in `rules_tests.rs`, which is at its size limit; their titles are short.
    let titled = |name: &str, action: &str, when: &str| {
        let mut field = ruled(num(name), action, when, None, None);
        field.label = Some("é".repeat(100));
        field
    };
    let c = coll(vec![
        titled("a", "required", "true"),
        titled("b", "readonly", "true"),
        titled("c", "valid", "false"),
    ]);
    let item = obj(json!({"a": null, "b": "1", "c": "1"}));
    let refused = on_write(&c, Some(&item), &obj(json!({"b": 2})), 0).err();
    let said = refused.map(|e| e.field_errors().into_iter().map(|f| f.message));
    let title = "é".repeat(64);
    let rest = [
        "required here",
        "locked and cannot be changed right now",
        "not valid",
    ];
    let cut = rest.map(|rest| format!("{title}… is {rest}."));
    assert_eq!(said.map(Vec::from_iter), Some(cut.to_vec()));
}
