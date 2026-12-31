//! The example of every filter operator and every rule variable, as the page `docs/reference/access-rules.md` shows it (issue #1262),
//! is a filter that the server compiles, on a column of the type the example names; and the shape of the value that the page prints for
//! an operator is the one the server reads (issue #1811).

use super::{filtered, refusal};
use headla_core::items::{operators, variables, ValueShape};
use serde_json::{json, Value};

// The closest test is `the_four_variables_compile_to_the_same_sql_as_before` in `rule_variables.rs`, which holds four variables by hand;
// it cannot walk the registries, so each example would have to be listed there a second time.
#[test]
fn every_example_on_the_page_parses_as_a_filter() {
    let examples = operators::shared()
        .all()
        .iter()
        .map(|o| (o.id(), o.meta().example))
        .chain(
            variables::shared()
                .all()
                .iter()
                .map(|v| (v.id(), v.example())),
        );
    assert!(!operators::shared().all().is_empty(), "no operator");
    assert!(!variables::shared().all().is_empty(), "no variable");
    for (id, example) in examples {
        let filter: Value = serde_json::from_str(example)
            .unwrap_or_else(|e| panic!("the example of {id} is no JSON: {e}: {example}"));
        let sql = filtered(&filter);
        assert!(
            sql.is_ok(),
            "the example of {id} is refused: {sql:?}: {example}"
        );
    }
}

/// The shape of the value that the server reads for the operator `id`, found by what it refuses.
fn shape_the_server_reads(id: &str) -> ValueShape {
    let with = |value: Value| json!({"status": {id: value}});
    let one = with(json!("draft"));
    if filtered(&one).is_ok() {
        // A variable that is a list stands only where a list is read.
        let list = with(json!({"_fn": "auth.roles"}));
        return if filtered(&list).is_ok() {
            ValueShape::List
        } else {
            ValueShape::One
        };
    }
    if filtered(&with(json!(["a", "b"]))).is_ok() {
        assert_eq!(refusal(&one), format!("\"{id}\" needs two values."));
        return ValueShape::TwoBounds;
    }
    assert_eq!(refusal(&one), format!("\"{id}\" needs true or false."));
    for value in [true, false] {
        let filter = with(json!(value));
        assert!(filtered(&filter).is_ok(), "{filter}");
    }
    ValueShape::TrueOrFalse
}

// The closest test is `a_value_that_is_not_true_or_false_is_refused` in `true_or_false.rs`, which holds four operators by hand; it cannot
// walk the registry, so an operator that declares the wrong shape would not be noticed there.
#[test]
fn every_operator_declares_the_shape_of_the_value_the_server_reads() {
    for operator in operators::shared().all() {
        let id = operator.id();
        assert_eq!(operator.meta().value, shape_the_server_reads(id), "{id}");
    }
}
