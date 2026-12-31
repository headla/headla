//! Benchmark: filter JSON to bound SQL, and to policy text.

use criterion::{criterion_group, criterion_main, Criterion};
use headla_core::*;
use headla_db::query::{condition_sql, filter_cond};
use sea_query::{Expr, PostgresQueryBuilder, Query};
use serde_json::json;
use std::hint::black_box;

#[path = "../tests/common/articles.rs"]
mod articles;

fn snapshot() -> Snapshot {
    articles::articles(vec![
        Field::new("status", FieldType::String),
        Field::new("title", FieldType::String),
        Field::new("views", FieldType::Integer),
    ])
}

fn bench(c: &mut Criterion) {
    let snap = snapshot();
    let filter = json!({"_and": [
        {"status": {"_eq": "published"}},
        {"views": {"_gte": 100}},
        {"_or": [{"title": {"_contains_any_case": "rust"}}, {"author": {"name": {"_eq": "Mara"}}}]}
    ]});
    c.bench_function("filter_to_bound_sql", |b| {
        b.iter(|| {
            let cond = filter_cond(&snap, "articles", "t0", black_box(&filter), 0).ok();
            cond.map(|c| {
                Query::select()
                    .expr(Expr::cust("1"))
                    .cond_where(c)
                    .to_owned()
                    .build(PostgresQueryBuilder)
            })
        })
    });
    c.bench_function("filter_to_policy_text", |b| {
        b.iter(|| condition_sql(&snap, "articles", black_box(&filter)).ok())
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
