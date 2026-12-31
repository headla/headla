//! The order in which formulas and `set` rules give their values (issue #1239): each after the fields it reads, so a `set` rule sees what
//! the formulas gave and a formula sees what a `set` rule gave. In a file of their own, because `rules_tests.rs`, `write_tests.rs` and
//! `check_tests.rs` are at or near their size limit.

use super::rules_tests::{calc, coll, num, obj, ruled};
use super::write::CANNOT_WORK_OUT;
use super::{check_change, check_collection, evaluate, on_write};
use crate::error::FieldError;
use crate::model::types::integer;
use crate::model::{Collection, Field};
use serde_json::{json, Value};

fn set(f: Field, when: &str, value: &str) -> Field {
    ruled(f, "set", when, Some(value), None)
}

/// What is written for `sent`, on a new item or on the stored one.
fn written(c: &Collection, stored: Option<Value>, sent: Value) -> Value {
    let stored = stored.map(obj);
    match on_write(c, stored.as_ref(), &obj(sent), 0) {
        Ok(out) => Value::Object(out),
        Err(e) => json!(format!("{:?}", e.field_errors())),
    }
}

/// `field: message` of the refusal of a change of the fields `changed`, or an empty text.
fn why(c: &Collection, changed: &[&str]) -> String {
    let refused = check_change(c, changed).err().map(|e| e.field_errors());
    refused.map_or_else(String::new, |bad| {
        format!("{}: {}", bad[0].field, bad[0].message)
    })
}

/// Free shipping over 100: the example of issue #95.
fn shop() -> Collection {
    coll(vec![
        num("price"),
        num("quantity"),
        set(num("shipping"), "total > 100", "0"),
        calc("total", "price * quantity"),
    ])
}

// Closest test: `set_a_value_when_overrides_what_the_client_sent` in `rules_tests.rs`; its `total` is a plain field.
#[test]
fn a_set_rule_reads_the_value_a_formula_gives_now() {
    let sent = json!({"price": 50, "quantity": 3, "shipping": 9});
    let made = json!({"price": 50, "quantity": 3, "shipping": 0, "total": 150});
    assert_eq!(written(&shop(), None, sent), made);
    // An update reads the new total, not the stored one, in both directions.
    let small = json!({"price": "50", "quantity": "1", "shipping": "9", "total": "50"});
    assert_eq!(
        written(&shop(), Some(small), json!({"quantity": 3})),
        json!({"quantity": 3, "shipping": 0, "total": 150})
    );
    // While the condition is false, the client's value stays.
    let big = json!({"price": "50", "quantity": "3", "shipping": "0", "total": "150"});
    assert_eq!(
        written(&shop(), Some(big), json!({"quantity": 1, "shipping": 9})),
        json!({"quantity": 1, "shipping": 9, "total": 50})
    );
}

// Closest test: `a_set_value_feeds_a_formula` in `rules_tests.rs`; its rule reads a plain field, and here every value goes on to the next.
#[test]
fn a_value_goes_on_through_formulas_and_set_rules_whatever_the_order_of_the_fields() {
    let mut fields = vec![
        calc("grand", "total + shipping"),
        set(num("shipping"), "total > 100", "0"),
        calc("total", "price - discount"),
        set(num("discount"), "price > 104", "10"),
        num("price"),
    ];
    for _ in 0..2 {
        let c = coll(fields.clone());
        assert_eq!(check_collection(&c), Ok(()));
        let sent = json!({"price": 105, "discount": 0, "shipping": 9});
        // The discount brings the total under 100, so the shipping stays.
        let out = json!({"price": 105, "discount": 10, "total": 95, "shipping": 9, "grand": 104});
        assert_eq!(written(&c, None, sent), out);
        let sent = json!({"price": 200, "discount": 0, "shipping": 9});
        let out = json!({"price": 200, "discount": 10, "total": 190, "shipping": 0, "grand": 190});
        assert_eq!(written(&c, None, sent), out);
        fields.reverse();
    }
}

// Closest test: `a_set_value_feeds_a_formula` in `rules_tests.rs`; there the value the client sent would work in the formula too.
#[test]
fn a_formula_that_fails_only_on_the_value_a_set_rule_replaces_is_not_refused() {
    let parts = set(num("parts"), "parts == 0", "1");
    let c = coll(vec![calc("each", "a / parts"), num("a"), parts]);
    let out = json!({"a": 6, "parts": 1, "each": 6});
    assert_eq!(written(&c, None, json!({"a": 6, "parts": 0})), out);
}

// Closest test: `a_formula_for_a_whole_number_field_is_rounded_so_a_write_never_fails_on_it` in `check_tests.rs`, about a formula.
#[test]
fn a_set_value_for_a_whole_number_field_is_rounded_like_a_formula() {
    let third = |kind| {
        let c = coll(vec![
            num("total"),
            set(Field::new("part", kind), "true", "total / 3"),
        ]);
        assert_eq!(check_collection(&c), Ok(()));
        written(&c, None, json!({"total": 10}))["part"].clone()
    };
    assert_eq!(third(integer::TYPE), json!(3));
    assert_eq!(third(num("n").field_type), json!(10.0 / 3.0));
}

// No test has a formula and a `set` rule on one field; the closest is `a_set_value_feeds_a_formula` in `rules_tests.rs`.
#[test]
fn a_set_rule_on_a_calculated_field_replaces_the_result_of_its_formula() {
    let capped = set(calc("total", "price * 2"), "total > 100", "100");
    let c = coll(vec![num("price"), capped, calc("tax", "total / 10")]);
    assert_eq!(check_collection(&c), Ok(()));
    let out = |price: i64| written(&c, None, json!({"price": price, "total": 7}));
    assert_eq!(out(80), json!({"price": 80, "total": 100, "tax": 10}));
    assert_eq!(out(40), json!({"price": 40, "total": 80, "tax": 8}));
}

// Closest test: the one above; there the formula always gives a result, and here it fails, so a write could be refused (issue #1457).
#[test]
fn a_set_rule_that_applies_also_replaces_a_formula_that_fails() {
    let refused = |field: &str| json!(format!("{:?}", [FieldError::new(field, CANNOT_WORK_OUT)]));
    let share = || calc("share", "a / b");
    let c = coll(vec![
        num("a"),
        num("b"),
        set(share(), "b == 0", "0"),
        calc("more", "share + 1"),
    ]);
    assert_eq!(check_collection(&c), Ok(()));
    let out = json!({"a": 6, "b": 0, "share": 0, "more": 1});
    assert_eq!(written(&c, None, json!({"a": 6, "b": 0})), out);
    let out = json!({"a": 6, "b": 2, "share": 3, "more": 4});
    assert_eq!(written(&c, None, json!({"a": 6, "b": 2})), out);
    // The failure stays when no rule gives a value: none applies, or the one that does fails too.
    for (when, value) in [("b == 1", "0"), ("b == 0", "1 / b")] {
        let c = coll(vec![num("a"), num("b"), set(share(), when, value)]);
        let said = written(&c, None, json!({"a": 6, "b": 0}));
        assert!(
            said.as_str().is_some_and(|s| s.contains(CANNOT_WORK_OUT)),
            "{when}: {said}"
        );
    }
    // A rule that reads the field itself has no result to read, and the stored one is out of date: it does not hide the failure.
    let stored = || Some(json!({"a": 6, "b": 0.01, "share": 600}));
    for (when, value) in [("share > 100", "100"), ("b == 0", "share + 1")] {
        let c = coll(vec![num("a"), num("b"), set(share(), when, value)]);
        assert_eq!(
            written(&c, stored(), json!({"b": 0})),
            refused("share"),
            "{when}"
        );
    }
    // After a rule that gave a value, the next one can read it.
    let both = set(set(share(), "b == 0", "200"), "share > 100", "100");
    let c = coll(vec![num("a"), num("b"), both]);
    assert_eq!(
        written(&c, stored(), json!({"b": 0})),
        json!({"b": 0, "share": 100})
    );
}

// Closest test: `set_a_value_when_overrides_what_the_client_sent` in `rules_tests.rs`; its value can always be worked out.
#[test]
fn the_value_of_a_set_rule_is_worked_out_only_while_its_condition_holds() {
    let with = |when| coll(vec![num("a"), num("b"), set(num("share"), when, "a / b")]);
    let c = with("b != 0");
    assert_eq!(check_collection(&c), Ok(()));
    let sent = json!({"a": 6, "b": 0, "share": 9});
    assert_eq!(written(&c, None, sent.clone()), sent);
    let out = json!({"a": 6, "b": 2, "share": 3});
    assert_eq!(written(&c, None, json!({"a": 6, "b": 2, "share": 9})), out);
    // A condition that an empty field leaves unknown does not hold either; one that holds still refuses a value that fails.
    let unknown = coll(vec![
        num("a"),
        num("b"),
        set(num("share"), "a > 1", "1 / b"),
    ]);
    assert_eq!(written(&unknown, None, json!({"b": 0})), json!({"b": 0}));
    let said = written(&with("true"), None, sent);
    assert!(
        said.as_str().is_some_and(|s| s.contains(CANNOT_WORK_OUT)),
        "{said}"
    );
}

// Closest test: `a_circle_names_the_formulas_in_it_and_no_other_field` in `check_tests.rs`; it has no rules.
#[test]
fn a_circle_through_a_set_rule_and_a_formula_is_refused_on_a_change_of_a_field_in_it() {
    let circle = coll(vec![
        num("total"),
        calc("tax", "grand / 10"),
        set(num("shipping"), "grand > 100", "0"),
        calc("grand", "total + shipping"),
    ]);
    let said = "shipping: These formulas and rules read each other in a circle: shipping, grand.";
    for changed in ["shipping", "grand"] {
        assert_eq!(why(&circle, &[changed]), said, "{changed}");
    }
    // The value of a rule counts like its condition.
    let by_value = coll(vec![set(num("a"), "true", "b"), calc("b", "a + 1")]);
    assert!(why(&by_value, &["a"]).contains("circle: a, b."));
    // One that was saved before the refusal stops no other change, and still gives its values: the rule first, as it did.
    assert_eq!(why(&circle, &["total"]), "");
    assert_eq!(why(&circle, &["tax"]), "");
    let stored = obj(json!({"total": 90, "shipping": 20, "grand": 110, "tax": 11}));
    let form = evaluate(&circle, &stored, 0);
    let is = |field: &str| form.values.get(field).cloned();
    assert_eq!(
        (is("shipping"), is("grand"), is("tax")),
        (Some(json!(0)), Some(json!(90)), Some(json!(9)))
    );
}

// Closest test: the one above; a circle without a formula is no fault, so it needs a model that can be saved.
#[test]
fn two_fields_that_fill_each_other_in_can_be_saved_and_a_formula_waits_for_both() {
    let c = coll(vec![
        set(num("fee"), "sum > 10", "1"),
        calc("sum", "home + work"),
        set(num("home"), "home == null", "work"),
        set(num("work"), "work == null", "home"),
    ]);
    assert_eq!(check_collection(&c), Ok(()));
    let out = json!({"home": 8, "work": 8, "sum": 16, "fee": 1});
    assert_eq!(written(&c, None, json!({"home": 8})), out);
    assert_eq!(written(&c, None, json!({"work": 8})), out);
}

// Closest test: `a_link_keeps_what_the_client_sent_whatever_its_stored_formula_or_set_rule_says` in `older_link_tests.rs`; no circle.
#[test]
fn only_a_rule_that_gives_a_value_makes_a_circle() {
    let checked = ruled(num("a"), "valid", "b > a", None, None);
    assert_eq!(
        why(&coll(vec![checked, calc("b", "a + 1")]), &["a", "b"]),
        ""
    );
}
