//! The full-text indexes of an older project (issue #29, review round 3): a project that already stores a long text whose words would make a
//! `tsvector` over 1 MB still starts, and the job that gives its long texts their index after the start (`Db::index_long_texts`) builds it
//! without blocking the writes to the table (`CREATE INDEX CONCURRENTLY`), replaces an index a stopped build left unusable, and is searched.
// Closest test: `a_word_of_a_long_text_uses_its_full_text_index_on_ten_thousand_rows` in `search_plans.rs`, which also starts a project with a
// long text field and no full-text index; that file is at 238 lines, and these cases (a start, an open write, a leftover index) pass 300 with it.

mod common;
#[path = "common/words.rs"]
mod words;

use common::config;
use headla_core::{Audit, Caller, Collection, Field};
use headla_db::{Db, SchemaRepository};
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, PgExecutor};
use std::time::Duration;

async fn run(db: &Db, sql: &str) {
    sqlx::query(AssertSqlSafe(sql.to_string()))
        .execute(&db.pool)
        .await
        .unwrap();
}

/// A project in `schema` whose `docs.body` is a long text field without a full-text index (made before full-text search) and holds a text
/// of 200,000 different words (about 1.4 MB): its whole `tsvector` would pass the 1 MB PostgreSQL allows.
async fn older_project(schema: &str) -> Db {
    let (db, _, guard) = Db::connect(&config(schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    run(
        &db,
        "CREATE TABLE docs (id bigserial PRIMARY KEY, body text)",
    )
    .await;
    run(
        &db,
        "INSERT INTO headla_collections (collection) VALUES ('docs')",
    )
    .await;
    run(
        &db,
        "INSERT INTO headla_fields (collection, field, type, full_text) VALUES ('docs', 'body', 'text', true)",
    )
    .await;
    run(&db, "INSERT INTO docs (body) SELECT string_agg('w' || g, ' ') FROM generate_series(1, 200000) g").await;
    db
}

/// The definitions of the full-text indexes of `docs` that PostgreSQL can use.
async fn usable(db: &Db) -> Vec<String> {
    let sql = "SELECT pg_get_indexdef(i.oid) FROM pg_index x JOIN pg_class i ON i.oid = x.indexrelid \
               WHERE x.indrelid = 'docs'::regclass AND i.relname LIKE 'headla\\_fts\\_%' AND x.indisvalid";
    sqlx::query_scalar(sql).fetch_all(&db.pool).await.unwrap()
}

/// Whether a build of a full-text index waits for a lock, seen from the database `on` is connected to.
async fn build_waiting(on: impl PgExecutor<'_>) -> bool {
    let waiting = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE datname = current_database() AND query ILIKE 'CREATE INDEX%headla\\_fts\\_%' AND wait_event_type = 'Lock')";
    sqlx::query_scalar(waiting).fetch_one(on).await.unwrap()
}

/// Whether another database of the server of `db` sees such a build as its own (issue #1147): the merge gate runs these tests at the same
/// time in several databases of one server. Asked in `postgres`, which every server has and no test builds an index in.
async fn build_waiting_elsewhere(db: &Db) -> bool {
    let options = db.pool.connect_options().as_ref().clone();
    let mut other = PgConnection::connect_with(&options.database("postgres"))
        .await
        .unwrap();
    let waiting = build_waiting(&mut other).await;
    other.close().await.unwrap();
    waiting
}

/// Wait until the index build is waiting for the open write (at most 20 s), and check that no other database takes it for its own.
async fn build_waits(db: &Db) {
    for _ in 0..200 {
        if build_waiting(&db.pool).await {
            assert!(
                !build_waiting_elsewhere(db).await,
                "a build in another database ends the wait"
            );
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the index build never started");
}

/// The ids the search of `term` finds in `docs`, ranked as a list is.
async fn found(db: &Db, term: &str) -> Vec<i64> {
    let docs = Collection {
        collection: "docs".into(),
        fields: vec![Field::primary_key(), words::body()],
        ..Default::default()
    };
    words::ranked(db, &docs, "id", term).await
}

/// The search finds the words of the long text before and after the letters its index holds, and those of a text written during the build.
async fn every_part_of_the_texts_is_found(db: &Db) {
    assert_eq!(
        found(db, "w12").await,
        [1],
        "a word in the first 50,000 letters"
    );
    assert_eq!(
        found(db, "w199999").await,
        [1],
        "a word after them, by its letters"
    );
    assert_eq!(found(db, "another").await, [3]);
}

#[tokio::test]
async fn an_older_project_starts_and_its_long_texts_are_indexed_after_the_start_while_writes_go_on()
{
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_fts_start_{}", std::process::id());
    let db = older_project(&schema).await;
    let (again, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("a project holding a long text starts");
    guard.release().await;
    let mut open: PgConnection = again.pool.acquire().await.unwrap().detach();
    open.execute("BEGIN; INSERT INTO docs (body) VALUES ('open write')")
        .await
        .unwrap();
    let job = again.index_long_texts();
    build_waits(&db).await;
    let other = "SET lock_timeout = '3s'; INSERT INTO docs (body) VALUES ('another write')";
    let written = db.pool.execute(other).await;
    assert!(
        written.is_ok(),
        "a write waits for the index build: {written:?}"
    );
    open.execute("COMMIT").await.unwrap();
    drop(open);
    assert_eq!(job.await.unwrap(), 1, "the one long text is indexed");
    let defs = usable(&db).await;
    assert_eq!(defs.len(), 1, "{defs:?}");
    assert!(
        defs[0].contains(r#"gin (to_tsvector('simple'::regconfig, "left"(body, 50000)))"#),
        "{defs:?}"
    );
    assert_eq!(
        again.index_long_texts().await.unwrap(),
        0,
        "nothing is left to index"
    );
    assert_eq!(
        usable(&db).await.len(),
        1,
        "once, however often the job runs"
    );
    every_part_of_the_texts_is_found(&db).await;
    again.pool.close().await;
    db.drop_schema().await;
}

#[tokio::test]
async fn an_index_a_stopped_build_left_unusable_is_replaced() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_fts_left_{}", std::process::id());
    let db = older_project(&schema).await;
    run(&db, "INSERT INTO docs (body) SELECT body FROM docs").await;
    // A unique index on the same words fails on the copied row and stays behind, unusable, as a stopped build leaves one.
    let failed = "CREATE UNIQUE INDEX CONCURRENTLY headla_fts_000000000000 ON docs ((to_tsvector('simple'::regconfig, left(body, 50000))))";
    assert!(db.pool.execute(failed).await.is_err());
    assert_eq!(db.index_long_texts().await.unwrap(), 1);
    assert_eq!(usable(&db).await.len(), 1);
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_index WHERE indrelid = 'docs'::regclass AND NOT indisvalid",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert_eq!(left, 0, "the unusable index is dropped");
    db.drop_schema().await;
}

/// What the full-text indexes of `docs` are made over: their definitions after `USING`, without their names.
async fn fts_defs(db: &Db) -> Vec<String> {
    let sql = "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'docs' AND indexname LIKE 'headla\\_fts\\_%'";
    let defs: Vec<String> = sqlx::query_scalar(sql).fetch_all(&db.pool).await.unwrap();
    defs.iter()
        .filter_map(|d| d.split_once(" USING "))
        .map(|(_, using)| using.to_string())
        .collect()
}

/// The switch of the long text `docs.body` (`repositories::model::fields::update`, merge gate of #293): off drops its index in the
/// change of the field, on makes it again, and a change that leaves the switch alone keeps it.
async fn switching_the_field_drops_and_makes_its_index(db: &Db, repo: &impl SchemaRepository) {
    let audit = || Audit::new(&Caller::system(None), "update", "fields", "docs.body");
    let made = fts_defs(db).await;
    let on = words::body();
    let mut off = on.clone();
    off.full_text = false;
    repo.update_field("docs", &on, &off, audit()).await.unwrap();
    assert_eq!(
        fts_defs(db).await,
        Vec::<String>::new(),
        "switched off: no full-text index"
    );
    repo.update_field("docs", &off, &on, audit()).await.unwrap();
    assert_eq!(
        fts_defs(db).await,
        made,
        "switched on: the index over the same words again"
    );
    let mut helped = on.clone();
    helped.help_text = "Words of the page".into();
    repo.update_field("docs", &on, &helped, audit())
        .await
        .unwrap();
    assert_eq!(
        fts_defs(db).await,
        made,
        "an unchanged switch keeps the index"
    );
}

// Closest test: `a_long_text_field_gets_its_full_text_index_when_it_is_made_and_a_short_one_does_not` in `crates/services/tests/indexes.rs`.
// The merge gate's mutation run runs only the tests of the crate it mutates, so the index a new field gets in
// `repositories::model::full_text::index` needs a test in `headla-db`; the tests above make their field by hand, before a start.
#[tokio::test]
async fn a_long_text_field_made_after_the_start_has_its_index_at_once_and_a_word_search_uses_it() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_fts_made_{}", std::process::id());
    let (db, repo) = words::fresh(&schema).await;
    // The start's job has run and found nothing: the field below is made after it, so its index can only come from the making of the field.
    assert_eq!(db.index_long_texts().await.unwrap(), 0);
    let docs = Collection {
        collection: "docs".into(),
        fields: vec![Field::primary_key(), words::body()],
        ..Default::default()
    };
    let audit = Audit::new(&Caller::system(None), "create", "collections", "docs");
    let made = repo.create_collection(&docs, audit).await;
    assert!(made.is_ok(), "{made:?}");
    let defs = fts_defs(&db).await;
    assert_eq!(
        defs.len(),
        1,
        "the field is made with its full-text index: {defs:?}"
    );
    assert!(
        defs[0].contains(r#"gin (to_tsvector('simple'::regconfig, "left"(body, 50000)))"#),
        "{defs:?}"
    );
    run(&db, "INSERT INTO docs (body) SELECT 'lorem ' || md5(g::text) || ' ipsum' FROM generate_series(1, 2000) g").await;
    run(&db, "ANALYZE docs").await;
    let plan = words::plan_of(&db, &docs, "ipsum").await;
    assert!(
        plan.contains("headla_fts_"),
        "a word search uses the full-text index: {plan}"
    );
    assert_eq!(
        found(&db, "ipsum").await.len(),
        2000,
        "and finds every row with the word"
    );
    switching_the_field_drops_and_makes_its_index(&db, &repo).await;
    db.drop_schema().await;
}
