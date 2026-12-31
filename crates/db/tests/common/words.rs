//! What the tests of the full-text search share (issues #29, #293): a fresh project in its own schema with the repository of its data
//! model, the plan of a search with the whole-table read shut off, and what a ranked search finds. Included by `#[path]` from `full_text_start.rs` and
//! `full_text_language.rs`, so each binary has only what it uses.

use headla_core::{Collection, Field, FieldType};
use headla_db::query::{rank_expr, search_cond};
use headla_db::{Db, PgSchemaRepository};
use sea_query::{Alias, Expr, PostgresQueryBuilder, Query, SelectStatement};
use sea_query_sqlx::SqlxBinder;
use sqlx::{AssertSqlSafe, Executor};

/// A long text `body` that is found by its words (its `full_text` switch on, issue #293).
pub fn body() -> Field {
    let mut f = Field::new("body", FieldType::Text);
    f.full_text = true;
    f
}

/// A project in the schema `schema` after its start, and the repository of its data model.
pub async fn fresh(schema: &str) -> (Db, PgSchemaRepository) {
    let (db, _, guard) = Db::connect(&super::common::config(schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let repo = PgSchemaRepository { db: db.clone() };
    (db, repo)
}

/// The search of `term` in `c` under the alias `t0`, with nothing selected yet.
fn search_of(c: &Collection, term: &str) -> SelectStatement {
    Query::select()
        .from_as(Alias::new(c.collection.as_str()), Alias::new("t0"))
        .cond_where(search_cond(
            c,
            "t0",
            term,
            &[],
            headla_core::time::DateOrder::Ymd,
        ))
        .to_owned()
}

/// The `column` of every row the search of `term` finds in `c`, ranked as a list is (ties by the column).
pub async fn ranked<T>(db: &Db, c: &Collection, column: &str, term: &str) -> Vec<T>
where
    T: for<'r> sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres> + Send + Unpin,
{
    let rank = rank_expr(c, "t0", term).expect("a long text is ranked");
    let (sql, values) = search_of(c, term)
        .column((Alias::new("t0"), Alias::new(column)))
        .order_by_expr(rank, sea_query::Order::Desc)
        .order_by_expr(Expr::cust("1"), sea_query::Order::Asc)
        .build_sqlx(PostgresQueryBuilder);
    sqlx::query_scalar_with(AssertSqlSafe(sql), values)
        .fetch_all(&db.pool)
        .await
        .unwrap()
}

/// The plan of the search of `term` in `c` with the whole-table read shut off (`enable_seqscan`), as text: it names the index that answers.
pub async fn plan_of(db: &Db, c: &Collection, term: &str) -> String {
    let (sql, values) = search_of(c, term)
        .expr(Expr::cust("count(*)"))
        .build_sqlx(PostgresQueryBuilder);
    let mut tx = db.pool.begin().await.unwrap();
    tx.execute("SET LOCAL enable_seqscan = off").await.unwrap();
    let rows: Vec<String> =
        sqlx::query_scalar_with(AssertSqlSafe(format!("EXPLAIN {sql}")), values)
            .fetch_all(&mut *tx)
            .await
            .unwrap();
    tx.rollback().await.unwrap();
    rows.join("\n")
}
