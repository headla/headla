//! The four operators that take true or false (`_is_null`, `_not_null`, `_is_empty`, `_not_empty`): what they read as one, and that
//! everything else is refused (issue #1184).

use super::{assert_refused, filtered};
use serde_json::json;

pub const OPERATORS: [&str; 4] = ["_is_null", "_not_null", "_is_empty", "_not_empty"];

/// Why `operator` refuses a value that is not true or false.
pub fn refused_by(operator: &str) -> String {
    format!("\"{operator}\" needs true or false.")
}

/// Closest test: `an_unknown_variable_is_refused_and_the_error_lists_the_known_ones` in `rule_variables.rs`. It cannot be extended: it
/// is about variable objects under every operator, and this is about plain values, known variables included, under these four.
#[test]
fn a_value_that_is_not_true_or_false_is_refused() {
    for operator in OPERATORS {
        for right in [
            json!("yes"),
            json!("null"),
            json!("TRUE"),
            json!(""),
            json!(null),
            json!(0.5),
            json!([true]),
            json!({}),
            json!({"_fn": "auth.role"}),
            json!({"_fn": "auth.roles"}),
        ] {
            assert_refused(&json!({"status": {operator: right}}), &refused_by(operator));
        }
    }
}

/// Closest test: `the_sql_of_every_operator_equals_the_recorded_copy` in `operator_sql.rs`. It cannot be extended: its values run under
/// every operator, and the texts and numbers that stand for true and false (as an address sends them) matter to these four only.
#[test]
fn the_texts_and_numbers_for_true_and_false_are_read_as_true_and_false() {
    for (operator, when_true, when_false) in [
        ("_is_null", "IS NULL", "IS NOT NULL"),
        ("_not_null", "IS NOT NULL", "IS NULL"),
    ] {
        for (rights, sql) in [
            (
                [json!(true), json!("true"), json!("1"), json!(1)],
                when_true,
            ),
            (
                [json!(false), json!("false"), json!("0"), json!(0)],
                when_false,
            ),
        ] {
            for right in rights {
                let filter = json!({"status": {operator: right}});
                let want = format!(r#""articles"."status" {sql}"#);
                assert_eq!(filtered(&filter), Ok(want), "{filter}");
            }
        }
    }
    let blank = r#"("articles"."status" IS NULL OR "articles"."status"::text IN ('', '[]', '{}'))"#;
    for (operator, yes, no) in [("_is_empty", "1", "0"), ("_not_empty", "0", "1")] {
        let sql = |right: &str| filtered(&json!({"status": {operator: right}}));
        assert_eq!(sql(yes), Ok(blank.to_string()), "{operator}");
        assert_eq!(sql(no), Ok(format!("NOT ({blank})")), "{operator}");
    }
}
