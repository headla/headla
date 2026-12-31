//! The SQL of `auth.person`, a field of the signed-in person, in a rule and a filter, and what is refused (issue #1138).

use super::ids::assert_never_fits;
use super::{assert_policy, filtered, refusal, COLUMNS};
use serde_json::json;

/// Issue #1138. Closest test: `the_four_variables_compile_to_the_same_sql_as_before` in `rule_variables.rs`, which holds the SQL recorded before the
/// registry; this variable came after it and takes a key. `_neq` is here because an empty value must not match every row.
#[test]
fn auth_person_compiles_to_the_expected_sql() {
    for field in ["email", "first_name", "last_name"] {
        let me = json!({"_fn": "auth.person", "field": field});
        let value = format!("CAST((auth.me('{field}')) AS text)");
        let equal = format!(r#""articles"."status" = {value}"#);
        let rule = json!({"status": {"_eq": me}});
        assert_eq!(filtered(&rule), Ok(equal.clone()));
        assert_policy(&rule, &equal);
        let other =
            format!(r#"({value} IS NOT NULL AND "articles"."status" IS DISTINCT FROM {value})"#);
        assert_eq!(filtered(&json!({"status": {"_neq": me}})), Ok(other));
        // A negation that is true for a null column needs the value too; one with a plain value beside the variable as well.
        for (negated, takes) in [
            ("_not_in", me.clone()),
            ("_not_in", json!(["draft", me])),
            ("_not_contains", me.clone()),
            ("_neq_any_case", me.clone()),
            ("_not_starts_with", me.clone()),
        ] {
            let sql = filtered(&json!({"status": {negated: takes}})).unwrap();
            let needs = format!(r#"{value} IS NOT NULL AND ("articles"."status" IS NULL OR (NOT "#);
            assert!(sql.starts_with(&needs), "{negated}: {sql}");
        }
        let outside = filtered(&json!({"status": {"_not_between": [me, "m"]}})).unwrap();
        let bounds =
            format!(r#"{value} IS NOT NULL AND ("articles"."status" NOT BETWEEN {value} AND 'm')"#);
        assert_eq!(outside, bounds);
        // A JSON list with an empty element holds a missing value, so `_contains` asks for the value as well.
        let holds = filtered(&json!({"tags": {"_contains": me}})).unwrap();
        let list = format!(r#"{value} IS NOT NULL AND (("articles"."tags" @> "#);
        assert!(holds.starts_with(&list), "{holds}");
        // The other values of `_in` match without the person.
        let one_of = filtered(&json!({"status": {"_in": ["draft", me]}})).unwrap();
        assert!(!one_of.contains("IS NOT NULL"), "{one_of}");
    }
    let uid = json!({"status": {"_neq": {"_fn": "auth.uid"}}});
    let unchanged = r#""articles"."status" IS DISTINCT FROM CAST((auth.uid()) AS text)"#;
    assert_eq!(filtered(&uid), Ok(unchanged.to_string()));
}

/// Issue #1138. Closest test: `an_unknown_variable_is_refused_and_the_error_lists_the_known_ones` in `rule_variables.rs`, about the name of the variable;
/// this is about the value of the key it declares, which must never reach the SQL. The message is about the key (issue #1166).
#[test]
fn a_field_outside_the_list_is_refused() {
    for field in ["password", "password_hash", "id", "Email", "", "email')--"] {
        let call = json!({"_fn": "auth.person", "field": field});
        assert_eq!(
            refusal(&json!({"status": {"_eq": call}})),
            "auth.person takes \"field\" (email, first_name or last_name) and no other key.",
            "{call}"
        );
    }
}

/// Issue #1175. Closest test: `a_variable_is_refused_on_a_column_its_value_has_no_cast_to` in `rule_variables.rs`, about a type PostgreSQL has no cast
/// for. It has one from text to every type, which then fails on each email and name, so the field has to hold text.
#[test]
fn auth_person_is_refused_on_a_field_that_holds_no_text() {
    let me = json!({"_fn": "auth.person", "field": "email"});
    let others = COLUMNS.iter().map(|(name, _, _)| *name);
    for field in others.filter(|name| *name != "status").chain(["id"]) {
        assert_never_fits(field, "auth.person", &me);
    }
}
