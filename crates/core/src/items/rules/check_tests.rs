//! Tests of what a data model change must pass (`check_collection`): a bad formula or rule is refused with a clear message. The
//! collections are built with the helpers of `rules_tests`, whose cases they continue.

use super::rules_tests::{calc, coll, num, refused_field, ruled};
use super::{check_change, check_collection, formula_from, MAX_MESSAGE, MAX_RULES};
use crate::model::types::{date_time, m2m, m2o, o2m, o2o, o2o_inverse, string, uuid};
use crate::model::{Collection, Field};
use serde_json::json;

fn why(c: &Collection) -> String {
    check_collection(c)
        .err()
        .and_then(|e| e.field_errors().into_iter().next())
        .map(|f| format!("{}: {}", f.field, f.message))
        .unwrap_or_default()
}

#[test]
fn the_data_model_refuses_a_bad_formula_or_rule_with_a_clear_message() {
    assert_eq!(
        why(&coll(vec![num("a"), calc("c", "a + b")])),
        "c: The formula: The formula reads \"b\", which is not a field. The fields are: a, c, id."
    );
    assert!(why(&coll(vec![calc("c", "1 +")]))
        .starts_with("c: The formula: The formula cannot be read"));
    assert_eq!(
        why(&coll(vec![calc("c", "c + 1")])),
        "c: A formula cannot read its own field."
    );
    assert!(why(&coll(vec![calc("c", "d + 1"), calc("d", "c + 1")])).contains("in a circle"));
    assert!(why(&coll(vec![
        Field::new("t", string::TYPE),
        calc("c", "t + 1")
    ]))
    .starts_with("c: The formula:"));
    let no_value = ruled(num("s"), "set", "true", None, None);
    assert_eq!(
        why(&coll(vec![no_value])),
        "s: A Set a value rule needs a value."
    );
    let odd = ruled(num("s"), "explode", "true", None, None);
    assert!(why(&coll(vec![odd])).starts_with("s: The rule action must be one of: "));
    let bad_when = ruled(num("s"), "required", "nope > 1", None, None);
    assert!(why(&coll(vec![bad_when])).contains("which is not a field"));
    assert_eq!(
        why(&coll(vec![
            num("a"),
            calc("c", "a * 2"),
            calc("d", "c + a")
        ])),
        ""
    );
}

#[test]
fn a_formula_that_gives_text_does_not_fit_a_number_field() {
    let c = coll(vec![Field::new("t", string::TYPE), calc("c", "upper(t)")]);
    assert_eq!(
        why(&c),
        "c: The formula gives text, which does not fit the type of this field."
    );
}

#[test]
fn a_formula_for_a_whole_number_field_is_rounded_so_a_write_never_fails_on_it() {
    // The closest test is `a_calculated_field_is_worked_out_and_a_client_value_is_ignored` (rules_tests); it uses a float field.
    let mut half = Field::new("h", crate::model::types::integer::TYPE);
    half.formula = Some("a / 2".into());
    let c = coll(vec![num("a"), half]);
    assert_eq!(why(&c), "");
    let form = super::evaluate(
        &c,
        json!({"a": 3}).as_object().unwrap_or(&Default::default()),
        0,
    );
    assert_eq!(form.values.get("h"), Some(&json!(2)));
}

#[test]
fn a_field_cannot_be_renamed_while_its_own_rule_reads_it() {
    // The closest test is `the_data_model_refuses_a_bad_formula_or_rule_with_a_clear_message`; it checks no rename.
    let end = ruled(
        num("end_date"),
        "valid",
        "end_date >= start_date",
        None,
        Some("Too early."),
    );
    let c = coll(vec![num("start_date"), end]);
    assert_eq!(super::reader_of(&c, "end_date"), Some("end_date"));
    assert_eq!(super::reader_of(&c, "start_date"), Some("end_date"));
}

#[test]
fn a_condition_must_give_true_or_false_and_a_set_value_must_fit_its_field() {
    // The closest test is `the_data_model_refuses_a_bad_formula_or_rule_with_a_clear_message`, which has one assert per refusal and
    // reads neither kind; its helpers are used here.
    let when = |w: &str| ruled(num("s"), "required", w, None, None);
    assert!(
        why(&coll(vec![num("a"), when("a + 1")])).contains("must give true or false, not a number")
    );
    assert!(why(&coll(vec![Field::new("t", string::TYPE), when("t")]))
        .contains("must give true or false"));
    assert_eq!(why(&coll(vec![num("a"), when("a > 1")])), "");
    let text = ruled(
        Field::new("t", string::TYPE),
        "set",
        "true",
        Some("0"),
        None,
    );
    assert!(why(&coll(vec![text])).contains("does not fit the type of this field"));
    let number = ruled(num("n"), "set", "true", Some("1 + 1"), None);
    assert_eq!(why(&coll(vec![number])), "");
}

#[test]
fn the_key_and_a_link_without_a_column_cannot_have_a_formula_or_a_set_rule() {
    // Extends `the_data_model_refuses_a_bad_formula_or_rule_with_a_clear_message`: it refuses by the same field and message.
    let mut key = Field::primary_key();
    key.formula = Some("1".into());
    assert!(why(&Collection {
        collection: "orders".into(),
        fields: vec![key],
        ..Default::default()
    })
    .starts_with("id: Only a field that holds a value of its own"));
    // Issue #1229: a link that has a column is refused too, or a computed key would pass by the checks of the links a client sends.
    for kind in [o2m::TYPE, m2o::TYPE, o2o::TYPE] {
        let link = || Field::new("lines", kind);
        let mut calculated = link();
        calculated.formula = Some("1".into());
        let set = ruled(link(), "set", "true", Some("1"), None);
        for field in [calculated, set] {
            let said = why(&coll(vec![field]));
            assert!(said.starts_with("lines: Only a field"), "{kind:?}: {said}");
        }
    }
    // Issue #1438: so is a uuid that points at the people who sign in; a plain uuid takes a value.
    let mut owner = Field::new("owner", uuid::TYPE);
    owner.formula = Some("code".into());
    let with = |owner: Field| why(&coll(vec![Field::new("code", string::TYPE), owner]));
    assert_eq!(with(owner.clone()), "");
    owner.related_collection = Some("users".into());
    assert!(with(owner).starts_with("owner: Only a field"));
}

#[test]
fn a_required_rule_is_refused_on_a_field_without_a_column_and_the_rules_that_need_none_are_not() {
    // The closest test is `the_key_and_a_link_without_a_column_cannot_have_a_formula_or_a_set_rule`; it is near 50 lines and holds one
    // kind of link, while a required rule is refused on every kind that has no column and allowed on the link that has one.
    let with = |kind, action| {
        why(&coll(vec![ruled(
            Field::new("lines", kind),
            action,
            "true",
            None,
            None,
        )]))
    };
    for kind in [o2m::TYPE, m2m::TYPE, o2o_inverse::TYPE] {
        assert_eq!(
            with(kind, "required"),
            "lines: A field that shows items linked to this one cannot have a Required rule: the item itself holds no value for it.",
            "{kind:?}"
        );
        for action in ["show", "readonly", "valid"] {
            assert_eq!(with(kind, action), "", "{kind:?} {action}");
        }
    }
    assert_eq!(with(m2o::TYPE, "required"), "");
    // What a field without a column is offered is the same answer (`offered_tests.rs`), not a second statement of it.
    let ids = |f: &Field| {
        super::actions::offered(f)
            .iter()
            .map(|a| a.id())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(&Field::new("lines", o2m::TYPE)),
        ["show", "readonly", "valid"]
    );
}

#[test]
fn a_required_rule_stored_on_links_stops_only_a_change_of_its_own_field() {
    // The closest test is the one above; it is about a collection whose fields are all new, and this one about a stored one (#1296).
    let link = |name| ruled(Field::new(name, o2m::TYPE), "required", "true", None, None);
    let c = coll(vec![num("a"), link("lines"), link("parts")]);
    let refused = |changed: &[&str]| refused_field(&c, changed);
    assert_eq!((refused(&[]), refused(&["a"])), (None, None));
    assert_eq!(refused(&["parts"]).as_deref(), Some("parts"));
    // Every other check is of the whole collection: a field that was removed can be one that a formula reads.
    let reads = coll(vec![num("a"), calc("c", "a + gone")]);
    assert!(check_change(&reads, &[]).is_err());
}

// Closest test: `the_data_model_refuses_a_bad_formula_or_rule_with_a_clear_message`. It cannot be extended because it starts from
// a collection that is already read; these cases are the reading of what a request or a stored field holds.
#[test]
fn a_formula_is_text_and_null_or_blank_text_is_none() {
    let read = |v| formula_from(&v).map_err(|e| e.field_errors().into_iter().next());
    assert_eq!(read(json!(null)).ok(), Some(None));
    assert_eq!(read(json!("  ")).ok(), Some(None));
    assert_eq!(read(json!(" a + 1 ")).ok(), Some(Some("a + 1".into())));
    let refused = read(json!(5)).err().flatten();
    assert!(refused.is_some_and(|f| f.field == "formula" && f.message == "The formula is text."));
}

#[test]
fn a_field_keeps_its_rules_when_it_is_read_and_null_is_no_rule() {
    let read = |rules: serde_json::Value| {
        let mut v = serde_json::to_value(num("a")).unwrap_or_default();
        v["rules"] = rules;
        serde_json::from_value::<Field>(v).map(|f| f.rules)
    };
    let kept = read(json!([{"action": "show", "when": "b > 1"}])).unwrap_or_default();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0].action.as_str(), kept[0].when.as_str()),
        ("show", "b > 1")
    );
    assert!(read(json!(null)).is_ok_and(|r| r.is_empty()));
}

#[test]
fn a_link_fits_every_type_and_text_fits_a_date_but_a_number_does_not() {
    // The closest test is `a_formula_that_gives_text_does_not_fit_a_number_field`; it holds one refusal and no link or date field.
    let link = || Field::new("lines", o2m::TYPE);
    assert_eq!(why(&coll(vec![link(), calc("c", "lines")])), "");
    let author = Field::new("author", m2o::TYPE);
    assert_eq!(why(&coll(vec![author, calc("c", "author")])), "");
    let day = |formula: &str| {
        let mut f = Field::new("day", date_time::TYPE);
        f.formula = Some(formula.into());
        why(&coll(vec![Field::new("t", string::TYPE), num("a"), f]))
    };
    assert_eq!(day("t"), "");
    assert_eq!(
        day("a"),
        "day: The formula gives a number, which does not fit the type of this field."
    );
}

#[test]
fn a_message_and_the_number_of_rules_have_a_limit() {
    // The closest test is `the_data_model_refuses_a_bad_formula_or_rule_with_a_clear_message`; it is near 50 lines and has no limit.
    let said = |signs: usize| {
        let message = "é".repeat(signs);
        why(&coll(vec![ruled(
            num("n"),
            "valid",
            "n > 1",
            None,
            Some(&message),
        )]))
    };
    assert_eq!((said(1), said(MAX_MESSAGE)), Default::default());
    assert_eq!(
        said(MAX_MESSAGE + 1),
        "n: A message is at most 200 characters."
    );
    let many = |rules: usize| {
        let one = |f: Field, _| ruled(f, "required", "n > 1", None, None);
        why(&coll(vec![(0..rules).fold(num("n"), one)]))
    };
    assert_eq!((many(1), many(MAX_RULES)), Default::default());
    assert_eq!(many(MAX_RULES + 1), "n: A field has at most 20 rules.");
}

#[test]
fn a_circle_names_the_formulas_in_it_and_no_other_field() {
    // The closest test is `the_data_model_refuses_a_bad_formula_or_rule_with_a_clear_message`; it has only the two fields of the circle.
    let c = coll(vec![
        num("a"),
        calc("e", "a * 2"),
        calc("c", "d + 1"),
        calc("d", "c + 1"),
    ]);
    assert_eq!(
        why(&c),
        "c: These formulas read each other in a circle: c, d."
    );
}

#[test]
fn only_a_rule_that_checks_a_value_asks_for_a_message() {
    // No test reads what the admin asks of an action; the closest, `a_condition_must_give_true_or_false_and_a_set_value_must_fit_its_field`,
    // checks saved rules.
    let all = super::actions::shared();
    let asks: Vec<&str> = all
        .ids()
        .filter(|id| all.get(id).is_some_and(|a| a.needs_message()))
        .collect();
    assert_eq!(asks, vec!["valid"]);
}
