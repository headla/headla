//! The SQL of every filter operator equals a copy recorded before the operators became a registry
//! (`operator_sql.golden.txt`): for each operator, on four field types, with nine kinds of value, the SQL text of
//! `condition_sql` (or the refusal). The filter JSON is public API, so a change here is a change to what clients
//! get. To record the file again after a deliberate change run
//! `cargo test -p headla-db --test operator_sql -- --ignored bless`.

use headla_core::*;
use headla_db::query::condition_sql;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Every operator of the filter language, and one that does not exist.
const OPERATORS: [&str; 27] = [
    "_eq",
    "_neq",
    "_lt",
    "_lte",
    "_gt",
    "_gte",
    "_in",
    "_not_in",
    "_between",
    "_not_between",
    "_is_null",
    "_not_null",
    "_is_empty",
    "_not_empty",
    "_contains",
    "_not_contains",
    "_contains_any_case",
    "_not_contains_any_case",
    "_starts_with",
    "_not_starts_with",
    "_starts_with_any_case",
    "_ends_with",
    "_not_ends_with",
    "_ends_with_any_case",
    "_eq_any_case",
    "_neq_any_case",
    "_bogus",
];

fn snapshot() -> Snapshot {
    Snapshot {
        collections: vec![Collection {
            collection: "articles".into(),
            fields: vec![
                Field::primary_key(),
                Field::new("status", FieldType::String),
                Field::new("views", FieldType::Integer),
                Field::new("tags", FieldType::Json),
                Field::new("live", FieldType::Boolean),
            ],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn values() -> Vec<Value> {
    vec![
        json!("x"),
        json!(5),
        json!(["a", "b"]),
        json!(null),
        json!(true),
        json!(false),
        json!({"_fn": "auth.roles"}),
        json!([1, 2]),
        json!([]),
    ]
}

/// One line for each operator, field and value.
fn recorded() -> String {
    let snap = snapshot();
    let mut out = String::new();
    for op in OPERATORS {
        for field in ["status", "views", "tags", "live"] {
            for value in values() {
                let filter = json!({ field: { op: value.clone() } });
                let result = match condition_sql(&snap, "articles", &filter) {
                    Ok(sql) => sql,
                    Err(e) => format!("REFUSED {e}"),
                };
                out.push_str(&format!("{op} {field} {value} => {result}\n"));
            }
        }
    }
    out
}

fn golden_path() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("tests/operator_sql.golden.txt")
}

#[test]
fn the_sql_of_every_operator_equals_the_recorded_copy() {
    let now = recorded();
    headla_testroot::recorded::assert_same(&golden_path(), &now, 900);
}

#[test]
#[ignore = "writes the recorded file"]
fn bless() {
    headla_testroot::recorded::bless(&golden_path(), &recorded());
}
