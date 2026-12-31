//! The plans of a search on a table of 10,000 rows (issue #105): a UUID is found with an index scan on its column, and a word of text with the trigram
//! index (PostgreSQL 16 documentation, Appendix F.35 `pg_trgm`), and a word of a long text with its full-text index (issue #29, chapter 12). The SQL
//! is the one `search_cond` makes, run through `EXPLAIN`.

mod common;

use common::config;
use headla_core::{Collection, Field, FieldType};
use headla_db::query::search_cond;
use headla_db::Db;
use sea_query::{Alias, Expr, PostgresQueryBuilder, Query};
use sea_query_sqlx::SqlxBinder;
use sqlx::{AssertSqlSafe, Postgres};

/// The plan PostgreSQL makes for `count(*)` of the rows the search finds, as text. With `scans_off` the planner is told not to read the whole table
/// when it has another way (`enable_seqscan`): the plan then shows whether the indexes can answer the search at all.
async fn plan(db: &Db, c: &Collection, term: &str, scans_off: bool) -> String {
    let (sql, values) = Query::select()
        .expr(Expr::cust("count(*)"))
        .from_as(Alias::new("docs"), Alias::new("t0"))
        .cond_where(search_cond(
            c,
            "t0",
            term,
            &[],
            headla_core::time::DateOrder::Ymd,
        ))
        .build_sqlx(PostgresQueryBuilder);
    let explained = format!("EXPLAIN (FORMAT JSON) {sql}");
    let mut tx = db.pool.begin().await.unwrap();
    if scans_off {
        sqlx::query("SET LOCAL enable_seqscan = off")
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    let plan =
        sqlx::query_scalar_with::<Postgres, serde_json::Value, _>(AssertSqlSafe(explained), values)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    tx.rollback().await.unwrap();
    plan.to_string()
}

/// Does the plan (as `plan` gives it) read the whole of `table` anywhere: a `Seq Scan` node on it, at any depth?
fn reads_all_of(plan: &str, table: &str) -> bool {
    fn walk(node: &serde_json::Value, table: &str) -> bool {
        let here = node["Node Type"] == "Seq Scan" && node["Relation Name"] == table;
        let below = |key: &str| match &node[key] {
            serde_json::Value::Array(nodes) => nodes.iter().any(|n| walk(n, table)),
            serde_json::Value::Object(_) => walk(&node[key], table),
            _ => false,
        };
        here || below("Plans") || below("Plan")
    }
    let parsed: serde_json::Value = serde_json::from_str(plan).unwrap_or_default();
    match &parsed {
        serde_json::Value::Array(top) => top.iter().any(|n| walk(n, table)),
        other => walk(other, table),
    }
}

async fn run(db: &Db, sql: &str) {
    sqlx::query(AssertSqlSafe(sql.to_string()))
        .execute(&db.pool)
        .await
        .unwrap();
}

/// The plan with the planner left to itself; when it reads the whole table (a table of 10,000 rows is cheap to read) the plan with that way shut, which
/// shows whether an index can answer the search at all.
async fn plan_with_an_index(db: &Db, c: &Collection, term: &str) -> String {
    let plain = plan(db, c, term, false).await;
    if plain.contains("Seq Scan") {
        plan(db, c, term, true).await
    } else {
        plain
    }
}

/// A table of 10,000 rows with an index on the UUID column and the trigram index on the text; one UUID and one word of a row.
async fn ten_thousand(db: &Db) -> (String, String) {
    run(
        db,
        "CREATE TABLE docs (id bigserial PRIMARY KEY, ref uuid, note text)",
    )
    .await;
    run(db, "CREATE INDEX docs_ref ON docs (ref)").await;
    run(db, "SELECT headla_trgm_index('docs', 'note')").await;
    run(db, "INSERT INTO docs (ref, note) SELECT gen_random_uuid(), md5(g::text) || ' lorem ipsum ' || md5((g * 7)::text) FROM generate_series(1, 10000) g").await;
    run(db, "ANALYZE docs").await;
    sqlx::query_as("SELECT ref::text, substr(note, 5, 12) FROM docs WHERE id = 4242")
        .fetch_one(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_uuid_uses_the_index_of_its_column_and_a_word_uses_the_trigram_index_on_ten_thousand_rows(
) {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_plans_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let (id, word) = ten_thousand(&db).await;
    let trigram: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_trgm')")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    // A UUID term is also looked for in the text, so without the trigram index the table is read whole and nothing here can be checked.
    if !trigram {
        assert!(
            std::env::var("CI").is_err(),
            "pg_trgm is missing on the CI database: the plans cannot be checked"
        );
        eprintln!("pg_trgm is not available here: the plans are not checked");
        db.drop_schema().await;
        return;
    }
    let fields = vec![
        Field::primary_key(),
        Field::new("ref", FieldType::Uuid),
        Field::new("note", FieldType::String),
    ];
    let docs = Collection {
        collection: "docs".into(),
        fields,
        ..Default::default()
    };
    let by_uuid = plan_with_an_index(&db, &docs, &id).await;
    assert!(
        by_uuid.contains("Index") && by_uuid.contains("docs_ref"),
        "a UUID search is an index scan: {by_uuid}"
    );
    assert!(
        !reads_all_of(&by_uuid, "docs"),
        "no Seq Scan on docs: {by_uuid}"
    );
    let by_word = plan_with_an_index(&db, &docs, &word).await;
    assert!(
        by_word.contains("Bitmap Index Scan") && by_word.contains("headla_trgm_"),
        "a text search uses the trigram index: {by_word}"
    );
    assert!(
        !reads_all_of(&by_word, "docs"),
        "no Seq Scan on docs: {by_word}"
    );
    // The check itself: a plan that reads the whole table is seen, at any depth.
    let seq = r#"[{"Plan": {"Node Type": "Aggregate", "Plans": [{"Node Type": "Seq Scan", "Relation Name": "docs"}]}}]"#;
    assert!(reads_all_of(seq, "docs") && !reads_all_of(seq, "other"));
    db.drop_schema().await;
}

/// Records `docs.body` as a long text field of a project made before full-text search, starts the project twice in `schema`, and gives the
/// definitions of the full-text indexes of `docs` then: the job the start begins makes the missing index (`Db::index_long_texts`), once,
/// however often the project starts.
async fn full_text_after_two_starts(db: &Db, schema: &str) -> Vec<String> {
    run(
        db,
        "INSERT INTO headla_collections (collection) VALUES ('docs')",
    )
    .await;
    run(
        db,
        "INSERT INTO headla_fields (collection, field, type, full_text) VALUES ('docs', 'body', 'text', true)",
    )
    .await;
    let full_text = "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'docs' AND indexname LIKE 'headla_fts_%'";
    let mut defs = Vec::new();
    for _ in 0..2 {
        let (again, _, guard) = Db::connect(&config(schema)).await.expect("a second start");
        guard.release().await;
        again.index_long_texts().await.unwrap();
        defs = sqlx::query_scalar(full_text)
            .fetch_all(&again.pool)
            .await
            .unwrap();
        again.pool.close().await;
    }
    defs
}

// Closest test: `a_uuid_uses_the_index_of_its_column_and_a_word_uses_the_trigram_index_on_ten_thousand_rows` above; its table has a short text
// only, and a long text with both indexes on it would take that test over 50 lines.
#[tokio::test]
async fn a_word_of_a_long_text_uses_its_full_text_index_on_ten_thousand_rows() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_fts_{}", std::process::id());
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    run(
        &db,
        "CREATE TABLE docs (id bigserial PRIMARY KEY, body text)",
    )
    .await;
    run(&db, "SELECT headla_trgm_index('docs', 'body')").await;
    let defs = full_text_after_two_starts(&db, &schema).await;
    assert_eq!(defs.len(), 1, "one index after two starts: {defs:?}");
    assert!(
        defs[0].contains(r#"USING gin (to_tsvector('simple'::regconfig, "left"(body, 50000)))"#),
        "{defs:?}"
    );
    run(&db, "INSERT INTO docs (body) SELECT 'lorem ' || md5(g::text) || ' ipsum' FROM generate_series(1, 10000) g").await;
    run(&db, "ANALYZE docs").await;
    let word: String = sqlx::query_scalar("SELECT md5(4242::text)")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    let mut body = Field::new("body", FieldType::Text);
    body.full_text = true;
    let docs = Collection {
        collection: "docs".into(),
        fields: vec![Field::primary_key(), body],
        ..Default::default()
    };
    let by_word = plan_with_an_index(&db, &docs, &word).await;
    assert!(
        by_word.contains("headla_fts_"),
        "a word of a long text uses the full-text index: {by_word}"
    );
    // The letters are matched too (nothing found before is lost); without pg_trgm that part reads the table, so only the full-text index is checked.
    let trigram: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_trgm')")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    if trigram {
        assert!(
            !reads_all_of(&by_word, "docs"),
            "no Seq Scan on docs: {by_word}"
        );
    }
    db.drop_schema().await;
}
