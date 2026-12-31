//! A search that goes through a link (issue #1772): the related table is looked at only for a word that one of its titles holds, so the search
//! of any other word is answered by the indexes of the searched text; and a title behind a row policy is not found by a caller who may not
//! read it. That a few rows look up their related items by key is in `linked_few_rows.rs`.
//!
//! The closest test is `search_plans.rs`, which looks at the plans of a collection without a link and is near the 300-line limit.

mod common;

use headla_core::items::search::Through;
use headla_core::time::DateOrder;
use headla_core::{Caller, Collection, Field, FieldType};
use headla_db::items::linked_terms::links_of_terms;
use headla_db::query::{search_cond, SearchedLink};
use headla_db::Db;
use sea_query::{Alias, Condition, Expr, PostgresQueryBuilder, Query};
use sea_query_sqlx::SqlxBinder;
use sqlx::{AssertSqlSafe, PgConnection};

/// 10,000 documents and 50 writers. Writer 7 is the only one called Mara and is hidden from the anonymous role.
const TABLES: &str = "
    CREATE TABLE writers (id bigint PRIMARY KEY, name text);
    INSERT INTO writers SELECT g, CASE g WHEN 7 THEN 'Mara Lind' ELSE 'Writer ' || g END FROM generate_series(1, 50) g;
    CREATE TABLE docs (id bigint PRIMARY KEY, writer bigint, editor bigint, note text);
    INSERT INTO docs SELECT g, g % 50 + 1, g % 50 + 1, md5(g::text) || ' lorem' FROM generate_series(1, 10000) g;
    SELECT headla_trgm_index('docs', 'note');
    ANALYZE docs; ANALYZE writers;
    GRANT SELECT ON docs, writers TO headla_anon;
    ALTER TABLE writers ENABLE ROW LEVEL SECURITY;
    CREATE POLICY seen ON writers FOR SELECT TO headla_anon USING (id <> 7)";

fn docs() -> Collection {
    let mut editor = Field::new("editor", FieldType::M2o);
    editor.searchable = false;
    Collection {
        collection: "docs".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("writer", FieldType::M2o),
            editor,
            Field::new("note", FieldType::String),
        ],
        ..Default::default()
    }
}

/// The two links as the service names them; the one of `editor` is not searched.
fn links() -> Vec<Through> {
    let link = |field: &str| Through {
        field: field.into(),
        collection: "writers".into(),
        display: "name".into(),
    };
    vec![link("editor"), link("writer")]
}

/// The fields of the links that a search of `docs` goes through, for each word.
async fn kept(conn: &mut PgConnection, search: &str) -> Vec<Vec<String>> {
    let found = links_of_terms(conn, &docs(), (search, &links()), &Condition::all())
        .await
        .unwrap();
    let names = |links: &Vec<SearchedLink>| links.iter().map(|l| l.link.field.clone()).collect();
    found.iter().map(names).collect()
}

/// `what` of the documents that the search finds, as a list read asks for it, with the words before the statement in `before`.
async fn search<T>(conn: &mut PgConnection, before: &str, what: &str, search: &str) -> T
where
    T: for<'r> sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres> + Send + Unpin,
{
    search_among(conn, Condition::all(), (before, what), search).await
}

/// The same among the documents that `filter` leaves.
async fn search_among<T>(
    conn: &mut PgConnection,
    filter: Condition,
    (before, what): (&str, &str),
    search: &str,
) -> T
where
    T: for<'r> sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres> + Send + Unpin,
{
    let through = links_of_terms(conn, &docs(), (search, &links()), &filter)
        .await
        .unwrap();
    let (sql, values) = Query::select()
        .expr(Expr::cust(what.to_string()))
        .from_as(Alias::new("docs"), Alias::new("t0"))
        .cond_where(filter)
        .cond_where(search_cond(&docs(), "t0", search, &through, DateOrder::Ymd))
        .build_sqlx(PostgresQueryBuilder);
    sqlx::query_scalar_with(AssertSqlSafe(format!("{before}{sql}")), values)
        .fetch_one(conn)
        .await
        .unwrap()
}

/// No link at all, for one word.
fn none() -> Vec<String> {
    Vec::new()
}

const COUNT: &str = "count(*)";

async fn with_tables(name: &str) -> Option<Db> {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return None;
    }
    let db = common::fresh(name).await;
    sqlx::raw_sql(TABLES).execute(&db.pool).await.unwrap();
    Some(db)
}

#[tokio::test]
async fn a_search_goes_through_a_link_only_for_a_word_that_a_related_title_holds() {
    let Some(db) = with_tables("linked").await else {
        return;
    };
    let mut conn = db.pool.acquire().await.unwrap();
    let writer = || vec!["writer".to_string()];
    assert_eq!(kept(&mut conn, "mara").await, [writer()]);
    assert_eq!(kept(&mut conn, "lorem").await, [none()]);
    assert_eq!(kept(&mut conn, "lorem mara").await, [vec![], writer()]);
    assert_eq!(
        kept(&mut conn, "\"mara lind\" x9").await,
        [writer(), vec![]]
    );
    assert!(kept(&mut conn, " ").await.is_empty());
    // 200 documents are of Mara, and each word may be found in its own place.
    for (words, found) in [("mara", 200), ("lorem mara", 200), ("mara writer", 0)] {
        assert_eq!(
            search::<i64>(&mut conn, "", COUNT, words).await,
            found,
            "{words}"
        );
    }
    // PostgreSQL takes 100 arguments in a call at most: a search of many links and words asks more questions than that.
    let many: Vec<Through> = links().into_iter().skip(1).cycle().take(120).collect();
    let words = "a1 b2 c3 mara d4 e5 f6 g7";
    let found = links_of_terms(&mut conn, &docs(), (words, &many), &Condition::all())
        .await
        .unwrap();
    let kept: Vec<usize> = found.iter().map(Vec::len).collect();
    assert_eq!(kept, [0, 0, 0, 120, 0, 0, 0, 0]);
    // Many rows: PostgreSQL may read all writers once, which is faster than a look-up for each document.
    assert!(found[3].iter().all(|link| !link.by_key));
    drop(conn);
    db.drop_schema().await;
}

// Closest test: the one above, whose collection of 10,000 rows is always asked about; this one is about the size from which it is.
#[tokio::test]
async fn the_related_titles_are_asked_first_from_five_thousand_rows_on() {
    let Some(db) = with_tables("linked_size").await else {
        return;
    };
    let mut conn = db.pool.acquire().await.unwrap();
    let writer = || vec!["writer".to_string()];
    for (rows, looked_behind) in [(5000, none()), (4999, writer())] {
        let cut = format!("DELETE FROM docs WHERE id > {rows}");
        sqlx::raw_sql(AssertSqlSafe(cut))
            .execute(&mut *conn)
            .await
            .unwrap();
        // It leaves the exact number of rows in the statistics.
        sqlx::raw_sql("VACUUM (FULL, ANALYZE) docs")
            .execute(&mut *conn)
            .await
            .unwrap();
        let words = kept(&mut conn, "lorem zz9").await;
        assert_eq!(words, [looked_behind.clone(), looked_behind], "{rows} rows");
        assert!(kept(&mut conn, " ").await.is_empty());
    }
    drop(conn);
    db.drop_schema().await;
}

#[tokio::test]
async fn a_title_the_caller_may_not_read_is_not_searched() {
    let Some(db) = with_tables("linked_rls").await else {
        return;
    };
    let mut tx = db.request_tx(&Caller::anon()).await.unwrap();
    assert_eq!(kept(&mut tx, "mara").await, [none()]);
    assert_eq!(search::<i64>(&mut tx, "", COUNT, "mara").await, 0);
    assert_eq!(search::<i64>(&mut tx, "", COUNT, "writer").await, 9800);
    tx.rollback().await.unwrap();
    db.drop_schema().await;
}

#[tokio::test]
async fn a_word_that_no_related_title_holds_is_answered_by_the_index_of_the_text() {
    let Some(db) = with_tables("linked_plan").await else {
        return;
    };
    let mut conn = db.pool.acquire().await.unwrap();
    let trigram = "EXISTS (SELECT 1 FROM pg_indexes WHERE schemaname = current_schema() AND indexname LIKE 'headla_trgm_%')";
    let trigram: bool = sqlx::query_scalar(AssertSqlSafe(format!("SELECT {trigram}")))
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    let ci = std::env::var("CI").is_ok();
    assert!(trigram || !ci, "pg_trgm is missing on the CI database");
    if trigram {
        let word: String = sqlx::query_scalar("SELECT substr(md5('4242'), 5, 12)")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        let explain = "EXPLAIN (FORMAT JSON) ";
        // The second filter leaves 200 documents, but no index finds them, so the index of the text has to (issue #1831).
        let by_editor = Condition::all().add(Expr::cust("t0.editor = 3"));
        for filter in [Condition::all(), by_editor] {
            let plan: serde_json::Value =
                search_among(&mut conn, filter, (explain, COUNT), &word).await;
            let plan = plan.to_string();
            assert!(plan.contains("headla_trgm_"), "{plan}");
            assert!(!plan.contains("Seq Scan"), "{plan}");
        }
    }
    drop(conn);
    db.drop_schema().await;
}

#[tokio::test]
async fn postgresql_does_not_compile_the_statements_of_headla() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("no_jit").await;
    // `session`: Headla has set it, whatever the server's own setting is.
    let jit = "SELECT setting, source FROM pg_settings WHERE name = 'jit'";
    let jit: (String, String) = sqlx::query_as(jit).fetch_one(&db.pool).await.unwrap();
    assert_eq!(jit, ("off".into(), "session".into()));
    db.drop_schema().await;
}
