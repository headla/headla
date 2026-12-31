//! Property tests for the filter compiler: any filter JSON either compiles to
//! SQL with every value bound as a parameter, or is refused with a 400; it
//! never panics and never pastes a value into the SQL text.

use headla_core::*;
use headla_db::query::filter_cond;
use proptest::prelude::*;
use sea_query::{Expr, PostgresQueryBuilder, Query};
use serde_json::{json, Value};

#[path = "common/articles.rs"]
mod articles;

fn snapshot() -> Snapshot {
    articles::articles(vec![
        Field::new("status", FieldType::String),
        Field::new("views", FieldType::Integer),
        Field::new("score", FieldType::Float),
        Field::new("live", FieldType::Boolean),
        Field::new("tags", FieldType::Json),
    ])
}

const OPS: [&str; 12] = [
    "_eq",
    "_neq",
    "_lt",
    "_gte",
    "_in",
    "_not_in",
    "_is_null",
    "_contains",
    "_contains_any_case",
    "_starts_with",
    "_between",
    "_is_empty",
];

fn leaf() -> impl Strategy<Value = Value> {
    let field = prop::sample::select(vec![
        "status", "views", "score", "live", "tags", "id", "nope",
    ]);
    let op = prop::sample::select(OPS.to_vec());
    let value = prop_oneof![
        "zq[a-z]{4,10}".prop_map(Value::from),
        any::<i32>().prop_map(Value::from),
        any::<bool>().prop_map(Value::from),
        Just(Value::Null),
        Just(json!(["zqaaaa", "zqbbbb"])),
    ];
    (field, op, value).prop_map(|(f, o, v)| json!({ f: { o: v } }))
}

fn filter() -> impl Strategy<Value = Value> {
    leaf().prop_recursive(3, 16, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(|v| json!({"_and": v})),
            prop::collection::vec(inner, 0..4).prop_map(|v| json!({"_or": v})),
            "zq[a-z]{4,8}".prop_map(|n| json!({"author": {"name": {"_eq": n}}})),
        ]
    })
}

/// Every string value in the filter that looks like test data.
fn values(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) if s.starts_with("zq") => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|x| values(x, out)),
        Value::Object(o) => o.values().for_each(|x| values(x, out)),
        _ => {}
    }
}

proptest! {
    #[test]
    fn compiles_with_bound_values_or_refuses(f in filter()) {
        match filter_cond(&snapshot(), "articles", "t0", &f, 0) {
            Ok(cond) => {
                let (sql, _) = Query::select().expr(Expr::cust("1")).cond_where(cond).to_owned().build(PostgresQueryBuilder);
                let mut seen = vec![];
                values(&f, &mut seen);
                for v in seen {
                    prop_assert!(!sql.contains(&v), "value {} pasted into {}", v, sql);
                }
            }
            Err(e) => prop_assert!(matches!(e, ApiError::InvalidQuery(_) | ApiError::Forbidden), "{e:?}"),
        }
    }

    #[test]
    fn arbitrary_json_never_panics(s in "\\PC{0,64}") {
        if let Ok(v) = serde_json::from_str::<Value>(&s) {
            let _ = filter_cond(&snapshot(), "articles", "t0", &v, 0);
        }
    }
}
