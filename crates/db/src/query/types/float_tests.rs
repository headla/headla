//! The SQL of the decimal type (issue #253): a `numeric` column, a value bound as exact text, a search by exact value.

use super::*;
use sea_query::{ColumnDef, PostgresQueryBuilder, Query, Table};
use serde_json::json;

/// The SQL of `SELECT <expr>` and the values bound to it.
fn select(e: Expr) -> (String, Vec<sea_query::Value>) {
    let (sql, values) = Query::select().expr(e).build(PostgresQueryBuilder);
    (sql, values.0)
}

#[test]
fn the_column_is_numeric_so_nothing_is_rounded_to_a_float() {
    assert_eq!(ENTRY.pg_type(), "numeric");
    let mut c = ColumnDef::new("price");
    ENTRY.column(&mut c);
    let sql = Table::create()
        .table("shop")
        .col(&mut c)
        .to_string(PostgresQueryBuilder);
    assert!(sql.contains("\"price\" numeric"), "{sql}");
}

#[test]
fn a_value_is_bound_as_the_text_it_is_written_as_and_cast_to_numeric() {
    for (given, bound) in [
        (json!(19.99), "19.99"),
        (json!("1234.50"), "1234.50"),
        (json!("0.30000000000000004"), "0.30000000000000004"),
        (json!(5), "5"),
        (json!(0.000001), "0.000001"),
        (json!(" -7.10 "), "-7.10"),
    ] {
        let e = ENTRY.typed_value(&given).unwrap_or_else(|e| panic!("{given}: {e}"));
        let (sql, values) = select(e);
        assert_eq!(sql, "SELECT CAST($1 AS numeric)", "{given}");
        assert_eq!(values, vec![sea_query::Value::String(Some(bound.to_string()))], "{given}");
    }
}

#[test]
fn a_value_that_is_not_a_plain_decimal_is_refused() {
    for bad in [json!("abc"), json!("1e3"), json!("1,5"), json!(true), json!(1e30), json!("9".repeat(31))] {
        assert!(ENTRY.typed_value(&bad).is_err(), "{bad}");
    }
}

#[test]
fn a_search_finds_the_exact_value_and_a_word_finds_nothing_here() {
    let col = Expr::cust("t0.price");
    let field = Field::new("price", FieldType::Float);
    let shape = |text: &str| headla_core::items::search::shape(text, headla_core::time::DateOrder::Ymd);
    let (sql, values) = select(ENTRY.search(col.clone(), &shape(" 19.99 "), &field).unwrap_or_else(|| panic!("no search")));
    assert_eq!(sql, "SELECT (t0.price) = CAST($1 AS numeric)");
    assert_eq!(values, vec![sea_query::Value::String(Some("19.99".to_string()))]);
    assert!(ENTRY.search(col.clone(), &shape("cheap"), &field).is_none());
    assert!(ENTRY.search(col, &shape("1e3"), &field).is_none(), "a float that is not a plain decimal is not searched");
}

#[test]
fn only_a_decimal_is_read_as_text() {
    assert!(ENTRY.exact_text());
    assert!(!crate::query::types::of(FieldType::Integer).exact_text());
    assert!(!crate::query::types::of(FieldType::String).exact_text());
}
