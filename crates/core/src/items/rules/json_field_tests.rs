//! Tests of what a data model change says of a formula or a rule that reads json fields (issues #1336 and #1828). A json field is tried
//! with every kind of value it can hold.
//!
//! Closest tests: `a_formula_that_gives_text_does_not_fit_a_number_field` and
//! `a_condition_must_give_true_or_false_and_a_set_value_must_fit_its_field` in `check_tests.rs`. They cannot be extended: that file is
//! at its size limit.

use super::check_collection;
use super::rules_tests::{coll, num, ruled};
use crate::model::types::{boolean, date_time, json, o2m, string};
use crate::model::Field;

/// What saving `field` says in a collection with the number `a`, the json fields `flag`, `name` and `scores`, and the link `lines`.
fn said_of(field: Field) -> String {
    let json = |name: &str| Field::new(name, json::TYPE);
    let link = Field::new("lines", o2m::TYPE);
    let fields = vec![num("a"), json("flag"), json("name"), json("scores"), link];
    let c = coll(fields.into_iter().chain([field]).collect());
    let errors = check_collection(&c).err().map(|e| e.field_errors());
    let errors = errors.into_iter().flatten();
    errors.map(|f| f.message).collect()
}

/// What saving `field` with this formula says.
fn formula(mut field: Field, formula: &str) -> String {
    field.formula = Some(formula.into());
    said_of(field)
}

#[test]
fn a_formula_is_accepted_when_one_value_of_a_json_field_helps() {
    for works in [
        "max(scores)",
        "size(scores) + 1",
        "coalesce(scores, [])",
        "scores[7]",
        "max(scores) + size(upper(name))",
        "scores == true ? 'x' : size(upper(lines))",
    ] {
        assert_eq!(formula(num("c"), works), "", "{works}");
    }
    let own = formula(num("c"), "concat(scores, 'x') + upper(a)");
    assert!(own.contains("upper needs text; got a number"), "{own}");
    // A json field takes a result of any kind.
    assert_eq!(formula(Field::new("copy", json::TYPE), "a + 1"), "");
}

#[test]
fn a_member_of_a_json_list_fits_a_field_of_every_kind() {
    for kind in [string::TYPE, boolean::TYPE, date_time::TYPE] {
        let field = || Field::new("c", kind);
        assert_eq!(formula(field(), "scores[0]"), "", "{kind:?}");
    }
    assert_eq!(formula(num("c"), "scores[0]"), "");
}

#[test]
fn two_json_fields_can_hold_values_of_two_kinds() {
    let text = || Field::new("c", string::TYPE);
    for works in [
        "flag ? upper(name) : 0",
        "flag == true ? name : 0",
        "flag == name ? 0 : 'x'",
        "scores[0] == true ? upper(scores[1]) : 0",
    ] {
        assert_eq!(formula(text(), works), "", "{works}");
    }
    // No value of the json fields gives text.
    let number = "The formula gives a number, which does not fit the type of this field.";
    for refused in ["flag ? 1 : 0", "flag == name ? 1 : 0"] {
        assert_eq!(formula(text(), refused), number, "{refused}");
    }
}

#[test]
fn a_refusal_names_every_kind_the_formula_gives_once() {
    let yes = |name| Field::new(name, boolean::TYPE);
    let does_not_fit = |gives| format!("{gives}, which does not fit the type of this field.");
    let text_only = formula(num("c"), "upper(scores)");
    assert_eq!(text_only, does_not_fit("The formula gives text"));
    let two = "flag == true ? 0 : 'x'";
    let said = formula(yes("c"), two);
    assert_eq!(said, does_not_fit("The formula gives text or a number"));
    let said = formula(num("c"), "flag == true ? true : 'x'");
    let gives = "The formula gives text or a yes or no";
    assert_eq!(said, does_not_fit(gives));

    let value = ruled(yes("c"), "set", "true", Some(two), None);
    let gives = "The value of a Set a value rule gives text or a number";
    assert_eq!(said_of(value), does_not_fit(gives));
    let when = ruled(num("c"), "required", two, None, None);
    let condition =
        "The condition of a Required rule must give true or false, not text or a number.";
    assert_eq!(said_of(when), condition);
}
