//! The `full_text` switch of a long text field (issues #293, #1263): switching it off asks PostgreSQL for the definition of an index only once
//! the index is known to be one of this schema's, so another schema that makes and drops indexes at that moment cannot fail it with
//! "could not open relation with OID", and the switch drops only the index of its own field.
// Closest test: `a_long_text_field_made_after_the_start_has_its_index_at_once_and_a_word_search_uses_it` in `full_text_start.rs`, whose helper
// `switching_the_field_drops_and_makes_its_index` already switches one field; that file is at 273 lines, so a race with a second
// connection and a table with two long texts pass 300 with it and live here.

mod common;

use headla_core::{Audit, Caller, Collection, Field, FieldType};
use headla_db::{Db, PgSchemaRepository, SchemaRepository};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn skipped() -> bool {
    std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1")
}

/// A project in the schema `schema` after its start, and the repository of its data model.
async fn fresh(schema: &str) -> (Db, PgSchemaRepository) {
    let (db, _, guard) = Db::connect(&common::config(schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let repo = PgSchemaRepository { db: db.clone() };
    (db, repo)
}

/// Does the schema `schema` still exist, asked on a new connection (the pool of the test is closed by then)?
async fn schema_exists(options: &sqlx::postgres::PgConnectOptions, schema: &str) -> bool {
    let mut conn = PgConnection::connect_with(options).await.unwrap();
    let found = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = $1)",
    )
    .bind(schema)
    .fetch_one(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();
    found
}

/// A long text field `name` with its `full_text` switch on or off.
fn long_text(name: &str, full_text: bool) -> Field {
    let mut f = Field::new(name, FieldType::Text);
    f.full_text = full_text;
    f
}

/// The collection `docs` with the long texts `fields`.
fn docs(fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key()];
    all.extend(fields);
    Collection {
        collection: "docs".into(),
        fields: all,
        ..Default::default()
    }
}

async fn make(repo: &impl SchemaRepository, c: &Collection) {
    let audit = Audit::new(&Caller::system(None), "create", "collections", "docs");
    repo.create_collection(c, audit).await.unwrap();
}

/// The columns (`body`, `title`, …) the full-text indexes of `docs` are made over, sorted.
async fn indexed_columns(db: &Db) -> Vec<String> {
    let sql = "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'docs' AND indexname LIKE 'headla\\_fts\\_%'";
    let defs: Vec<String> = sqlx::query_scalar(sql).fetch_all(&db.pool).await.unwrap();
    let mut columns: Vec<String> = ["body", "title"]
        .iter()
        .filter(|c| defs.iter().any(|d| d.contains(&format!("\"left\"({c}, "))))
        .map(|c| c.to_string())
        .collect();
    columns.sort();
    columns
}

async fn update(repo: &impl SchemaRepository, old: &Field, new: &Field) -> Result<(), String> {
    let audit = Audit::new(&Caller::system(None), "update", "fields", "docs.body");
    repo.update_field("docs", old, new, audit)
        .await
        .map_err(|e| e.to_string())
}

/// Makes and drops full-text indexes (named like ours, over a table also called `docs`) in `schema` over and over until `stop` is set: the catalog of the server holds an index that is gone a moment
/// later, which a query reading the definition of every index it meets cannot open.
async fn churn(mut conn: PgConnection, schema: String, stop: Arc<AtomicBool>) {
    let setup = format!("CREATE SCHEMA {schema}; CREATE TABLE {schema}.docs (a text, b text)");
    sqlx::raw_sql(AssertSqlSafe(setup))
        .execute(&mut conn)
        .await
        .unwrap();
    while !stop.load(Ordering::Relaxed) {
        // One statement at a time: several in one call are one transaction, and no other session would see an index that is made and dropped in it.
        let mut round = Vec::new();
        for n in 0..6 {
            round.push(format!(
                "CREATE INDEX headla_fts_{n} ON {schema}.docs USING gin (to_tsvector('simple', a))"
            ));
        }
        for n in 0..6 {
            round.push(format!("DROP INDEX {schema}.headla_fts_{n}"));
        }
        for statement in round {
            sqlx::raw_sql(AssertSqlSafe(statement))
                .execute(&mut conn)
                .await
                .unwrap();
        }
    }
    let teardown = format!("DROP SCHEMA {schema} CASCADE");
    sqlx::raw_sql(AssertSqlSafe(teardown))
        .execute(&mut conn)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_switch_goes_off_and_on_while_another_schema_makes_and_drops_indexes() {
    if skipped() {
        return;
    }
    let schema = format!("headla_it_fts_race_{}", std::process::id());
    let (db, repo) = fresh(&schema).await;
    make(&repo, &docs(vec![long_text("body", true)])).await;
    let (on, mut off) = (long_text("body", true), long_text("body", true));
    off.full_text = false;
    let other = db.pool.connect_options().as_ref().clone();
    let conn = PgConnection::connect_with(&other).await.unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let mut noise = vec![tokio::spawn(churn(
        conn,
        format!("{schema}_noise0"),
        Arc::clone(&stop),
    ))];
    for n in 1..4 {
        let conn = PgConnection::connect_with(&other).await.unwrap();
        noise.push(tokio::spawn(churn(
            conn,
            format!("{schema}_noise{n}"),
            Arc::clone(&stop),
        )));
    }
    // A time limit, so a loop that never ends fails the test instead of hanging it.
    let rounds = tokio::time::timeout(Duration::from_secs(120), async {
        for round in 0..300 {
            update(&repo, &on, &off)
                .await
                .unwrap_or_else(|e| panic!("off, round {round}: {e}"));
            assert!(indexed_columns(&db).await.is_empty(), "round {round}");
            update(&repo, &off, &on)
                .await
                .unwrap_or_else(|e| panic!("on, round {round}: {e}"));
            assert_eq!(indexed_columns(&db).await, ["body"], "round {round}");
        }
    })
    .await;
    stop.store(true, Ordering::Relaxed);
    for n in noise {
        n.await.unwrap();
    }
    assert!(rounds.is_ok(), "the switch rounds ended in time");
    db.drop_schema().await;
}

#[tokio::test]
async fn switching_one_long_text_off_drops_only_its_own_index() {
    if skipped() {
        return;
    }
    let schema = format!("headla_it_fts_two_{}", std::process::id());
    let (db, repo) = fresh(&schema).await;
    let options = db.pool.connect_options().as_ref().clone();
    let (body, title) = (long_text("body", true), long_text("title", true));
    make(&repo, &docs(vec![body.clone(), title.clone()])).await;
    assert_eq!(indexed_columns(&db).await, ["body", "title"]);
    update(&repo, &body, &long_text("body", false))
        .await
        .unwrap();
    assert_eq!(
        indexed_columns(&db).await,
        ["title"],
        "the index of the other field stays"
    );
    update(&repo, &title, &long_text("title", false))
        .await
        .unwrap();
    assert!(indexed_columns(&db).await.is_empty());
    assert!(schema_exists(&options, &schema).await);
    db.drop_schema().await;
    assert!(
        !schema_exists(&options, &schema).await,
        "the check schema is gone after the test"
    );
}
