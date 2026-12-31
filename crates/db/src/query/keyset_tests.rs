//! The SQL of keyset paging (issue #525). New file because the closest tests, `query_tests.rs`
//! (`sort_orders_text_without_case_numbers_by_value_and_nulls_by_direction`), hold the ORDER BY this follows but are near the
//! size limit of a file; the rows each page finds are proven against PostgreSQL in `crates/services/tests/queries.rs`.
use super::*;
use sea_query::{Expr, PostgresQueryBuilder, Query};
use serde_json::{json, Value};

use crate::query::tests::{articles, order_by};

fn posts() -> Collection {
    let snap = articles::articles(vec![
        Field::new("title", FieldType::String),
        Field::new("views", FieldType::Integer),
        Field::new("price", FieldType::Float),
    ]);
    snap.collection("articles").cloned().unwrap_or_default()
}

fn sort(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| k.to_string()).collect()
}

/// The WHERE of a condition, with its values as they are bound.
fn sql(cond: sea_query::Condition) -> (String, Vec<String>) {
    let (sql, values) = Query::select()
        .expr(Expr::cust("1"))
        .cond_where(cond)
        .to_owned()
        .build(PostgresQueryBuilder);
    let values = values.0.iter().map(|v| format!("{v:?}")).collect();
    (
        sql.split_once(" WHERE ")
            .map(|(_, w)| w.to_string())
            .unwrap_or_default(),
        values,
    )
}

fn after_values(keys: &[&str], values: Vec<Value>) -> ApiResult<After> {
    after(&posts(), "t0", &sort(keys), Some(&values))
}

#[test]
fn a_descending_key_gets_a_bound_an_index_answers_and_its_nulls_come_after() {
    let plan = after_values(&["-views"], vec![json!(812), json!(41)]).unwrap();
    let (main, values) = sql(plan.main);
    assert_eq!(
        main,
        "\"t0\".\"views\" <= $1 AND (\"t0\".\"views\" < $2 OR \"t0\".\"views\" IS NULL OR (\"t0\".\"views\" = $3 AND \"t0\".\"id\" > $4))"
    );
    assert_eq!(values.len(), 4, "every value is bound: {values:?}");
    let (tail, _) = sql(plan.tail.unwrap());
    assert_eq!(tail, "\"t0\".\"views\" IS NULL");
    // The key is never null, so it sorts the way its primary key index reads it (no NULLS FIRST, which that index cannot
    // give). Moved here from `sort_orders_text_without_case_numbers_by_value_and_nulls_by_direction` (`query_tests.rs`), which
    // is at the size limit of a file.
    assert_eq!(
        order_by(&["id"]).as_deref(),
        Ok("\"t0\".\"id\" ASC, \"t0\".\"id\" ASC")
    );
    assert_eq!(
        order_by(&["-id"]).as_deref(),
        Ok("\"t0\".\"id\" DESC, \"t0\".\"id\" ASC")
    );
}

#[test]
fn text_compares_without_case_and_a_null_value_compares_as_null() {
    let plan = after_values(&["title"], vec![Value::Null, json!(3)]).unwrap();
    assert!(plan.tail.is_none(), "ascending: the nulls came first");
    let (main, _) = sql(plan.main);
    assert_eq!(
        main,
        "(lower(\"t0\".\"title\")) IS NOT NULL OR ((lower(\"t0\".\"title\")) IS NULL AND \"t0\".\"id\" > $1)"
    );
    let plan = after_values(&["title"], vec![json!("Mara"), json!(3)]).unwrap();
    let (main, _) = sql(plan.main);
    assert!(
        main.starts_with("(lower(\"t0\".\"title\")) >= (lower($1)) AND "),
        "{main}"
    );
    let plan = after_values(&["-views"], vec![Value::Null, json!(3)]).unwrap();
    let (main, _) = sql(plan.main);
    assert_eq!(
        main,
        "\"t0\".\"views\" IS NULL AND (\"t0\".\"views\" IS NULL AND \"t0\".\"id\" > $1)"
    );
    assert!(
        plan.tail.is_none(),
        "descending from a null: only the other nulls are left"
    );
}

#[test]
fn the_first_page_has_no_condition_and_the_cursor_of_a_row_reads_its_sort_values() {
    let plan = after(&posts(), "t0", &sort(&["-views"]), None).unwrap();
    assert!(plan.tail.is_none());
    assert_eq!(sql(plan.main).0, "TRUE");
    let by_relation = after(&posts(), "t0", &sort(&["author.name"]), None);
    assert!(
        by_relation.is_err(),
        "the first page already says the list does not page by cursor"
    );
    let row = json!({"id": 9, "views": 70, "title": "A"});
    let place = place_of(
        &posts(),
        &sort(&["-views", "title"]),
        row.as_object().unwrap(),
    )
    .unwrap();
    assert_eq!(
        Cursor::parse(&Cursor::From(place).to_string()).unwrap(),
        Cursor::From(vec![json!(70), json!("A"), json!(9)])
    );
}

#[test]
fn a_cursor_that_does_not_fit_the_list_is_refused() {
    for (keys, values) in [
        (vec!["-views"], vec![json!(1)]),
        (vec!["-views"], vec![json!("many"), json!(1)]),
        (vec!["author.name"], vec![json!("x"), json!(1)]),
        (vec!["ghost"], vec![json!(1), json!(1)]),
        (vec![], vec![json!("not a key")]),
    ] {
        let refused = after_values(&keys, values);
        assert!(
            matches!(refused, Err(ApiError::InvalidQuery(_))),
            "{keys:?}"
        );
    }
    // A value that does not fit is repeated up to 64 characters (issue #1705).
    for (key, what) in [("price", "a decimal number"), ("views", "a whole number")] {
        let long = json!("k".repeat(1_000_000));
        let refused = after_values(&[key], vec![long, json!(1)]).err();
        let said = refused.map(|e| e.to_string()).unwrap_or_default();
        let told = format!("\"{}…\" is not {what}.", "k".repeat(64));
        assert!(said.ends_with(&told) && said.len() < 200, "{what}");
    }
}
