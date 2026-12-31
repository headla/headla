//! The triggers that forget the versions, the draft and the scheduled changes of an item that goes (issue #1852), in the database alone: a start
//! adds them to the collections of an older project, whatever way the items go, and they give nobody a right.
//!
//! The closest test is `a_batch_changes_and_removes_the_rows_it_made_itself` in `batch_callers.rs`: it deletes an item through the repository.
//! It cannot be extended: its table is made after the start, and these cases need a second start and statements that no request sends.

mod common;
#[path = "common/schema.rs"]
mod schema;

use common::another_process;
use headla_db::Db;
use schema::schema;

async fn run(db: &Db, sql: &str) {
    let done = sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&db.pool);
    done.await.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// What is kept for each item, such as `old_notes 1 RDS` for its revision, draft and schedule.
async fn kept(db: &Db) -> Vec<String> {
    let sql = "SELECT collection || ' ' || item_key || ' ' || string_agg(letter, '' ORDER BY letter DESC) FROM (
                 SELECT collection, item_key, 'R' AS letter FROM headla_revisions
                 UNION ALL SELECT collection, item_key, 'D' FROM headla_drafts
                 UNION ALL SELECT collection, item_key, 'A' FROM headla_schedules) k
               GROUP BY collection, item_key ORDER BY 1";
    sqlx::query_scalar(sql).fetch_all(&db.pool).await.unwrap()
}

/// A project of an older build: two collections without triggers, one that has lost its table, and what is kept of items 1 to 4 of
/// each. The items 1 to 3 are there; item 4 went long ago.
const OLD: &str = "
    CREATE TABLE old_notes (id bigserial PRIMARY KEY);
    CREATE TABLE old_pages (id text PRIMARY KEY, note bigint REFERENCES old_notes ON DELETE CASCADE);
    INSERT INTO headla_collections (collection) VALUES ('old_notes'), ('old_pages'), ('no_table');
    INSERT INTO old_notes SELECT FROM generate_series(1, 3);
    INSERT INTO old_pages SELECT n::text, n FROM generate_series(1, 3) n;
    INSERT INTO headla_revisions (collection, item_key, version, action, data)
      SELECT collection, n, 1, 'create', '{}' FROM headla_collections, generate_series(1, 4) n;
    INSERT INTO headla_drafts (collection, item_key, data) SELECT collection, item_key, '{}' FROM headla_revisions;
    INSERT INTO headla_schedules (collection, item_key, run_at, action) SELECT collection, item_key, now(), 'change' FROM headla_revisions";

/// What is kept for the items `keys` of the two collections, and for all four of the one without a table, which nobody can look up.
fn expected(notes: &[i64], pages: &[i64]) -> Vec<String> {
    let of = |coll: &'static str, keys: &[i64]| {
        let lines = keys.iter().map(|k| format!("{coll} {k} RDA"));
        lines.collect::<Vec<_>>()
    };
    let without_table = of("no_table", &[1, 2, 3, 4]);
    [
        without_table,
        of("old_notes", notes),
        of("old_pages", pages),
    ]
    .concat()
}

#[tokio::test]
async fn a_start_makes_an_older_project_forget_items_whatever_way_they_go() {
    let Some(first) = schema("gone").await else {
        return;
    };
    run(&first, OLD).await;
    let db = another_process(&first).await;
    let started = kept(&db).await;
    run(&db, "DELETE FROM old_notes WHERE id = 1").await;
    let cascaded = kept(&db).await;
    run(&db, "DELETE FROM old_pages").await;
    let all = kept(&db).await;
    // A start leaves a collection that has its triggers alone.
    run(
        &db,
        "INSERT INTO headla_drafts (collection, item_key, data) VALUES ('old_pages', '9', '{}')",
    )
    .await;
    another_process(&first).await.pool.close().await;
    let again = kept(&db).await;
    run(&db, "TRUNCATE old_notes CASCADE").await;
    let truncated = kept(&db).await;
    let rights: (bool, bool) = sqlx::query_as(
        "SELECT has_function_privilege('headla_anon', 'headla_forget_items()', 'EXECUTE'),
                has_function_privilege('headla_authenticated', 'headla_forget_items()', 'EXECUTE')",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    db.pool.close().await;
    first.drop_schema().await;

    assert_eq!(started, expected(&[1, 2, 3], &[1, 2, 3]));
    assert_eq!(cascaded, expected(&[2, 3], &[2, 3]));
    assert_eq!(all, expected(&[2, 3], &[]));
    assert_eq!(again.last().map(String::as_str), Some("old_pages 9 D"));
    assert_eq!(truncated, expected(&[], &[]));
    assert_eq!(rights, (false, false), "nobody else makes a trigger of it");
}

/// A request role that could run SQL of its own puts a table of the same name before the real one; the clean-up still reaches the real one.
#[tokio::test]
async fn a_temporary_table_does_not_take_the_place_of_the_real_one() {
    let Some(first) = schema("gone_temp").await else {
        return;
    };
    run(&first, OLD).await;
    let db = another_process(&first).await;
    let mut conn = db.pool.acquire().await.unwrap();
    let sql = "GRANT SELECT, DELETE ON old_pages TO headla_authenticated;
               SET ROLE headla_authenticated;
               CREATE TEMP TABLE headla_drafts (collection text, item_key text);
               DELETE FROM old_pages WHERE id = '1';
               RESET ROLE; DROP TABLE pg_temp.headla_drafts";
    let done = sqlx::raw_sql(sql).execute(&mut *conn).await;
    drop(conn);
    let after = kept(&db).await;
    db.pool.close().await;
    first.drop_schema().await;
    done.unwrap();
    assert_eq!(after, expected(&[1, 2, 3], &[2, 3]));
}

/// 10,000 more notes, each with a page that goes with it, and what is kept of each. `forgets` gets a line for each statement that deletes from
/// one of the three tables.
const MANY: &str = "
    CREATE INDEX ON old_pages (note);
    INSERT INTO old_notes SELECT generate_series(11, 10010);
    INSERT INTO old_pages SELECT n::text, n FROM generate_series(11, 10010) n;
    INSERT INTO headla_revisions (collection, item_key, version, action, data)
      SELECT coll, n, 1, 'create', '{}' FROM unnest(ARRAY['old_notes', 'old_pages']) coll, generate_series(11, 10010) n;
    INSERT INTO headla_drafts (collection, item_key, data)
      SELECT collection, item_key, '{}' FROM headla_revisions WHERE item_key::int > 10;
    INSERT INTO headla_schedules (collection, item_key, run_at, action)
      SELECT collection, item_key, now(), 'change' FROM headla_revisions WHERE item_key::int > 10;
    CREATE TABLE forgets (place text);
    CREATE FUNCTION note_forget() RETURNS trigger LANGUAGE plpgsql AS
      $$ BEGIN INSERT INTO forgets VALUES (TG_TABLE_NAME); RETURN NULL; END $$;
    CREATE TRIGGER note_forget AFTER DELETE ON headla_revisions FOR EACH STATEMENT EXECUTE FUNCTION note_forget();
    CREATE TRIGGER note_forget AFTER DELETE ON headla_drafts FOR EACH STATEMENT EXECUTE FUNCTION note_forget();
    CREATE TRIGGER note_forget AFTER DELETE ON headla_schedules FOR EACH STATEMENT EXECUTE FUNCTION note_forget()";

/// However many items go in one statement, what is kept of them is forgotten in one statement for each table and collection (issue #1905).
///
/// Closest test: the first one here. It cannot be extended: it compares everything that is kept after each of its steps, a second start among
/// them, and the 10,000 items and the triggers that count would have to be there in all of them.
#[tokio::test]
async fn many_items_that_go_at_once_are_forgotten_in_one_statement_for_each_table() {
    let Some(first) = schema("gone_many").await else {
        return;
    };
    run(&first, OLD).await;
    let db = another_process(&first).await;
    run(&db, MANY).await;
    let before = kept(&db).await.len();
    // The limit ends a clean-up that runs once for each item.
    let delete = "SET LOCAL statement_timeout = '60s'; DELETE FROM old_notes WHERE id > 10";
    let deleted = sqlx::raw_sql(delete).execute(&db.pool).await;
    let after = kept(&db).await;
    let forgets = "SELECT place, count(*) FROM forgets GROUP BY place ORDER BY place";
    let forgets: Vec<(String, i64)> = sqlx::query_as(forgets).fetch_all(&db.pool).await.unwrap();
    db.pool.close().await;
    first.drop_schema().await;

    assert_eq!(deleted.unwrap().rows_affected(), 10_000);
    assert_eq!(before, 20_000 + expected(&[1, 2, 3], &[1, 2, 3]).len());
    assert_eq!(after, expected(&[1, 2, 3], &[1, 2, 3]));
    let once_for_each_collection = ["headla_drafts", "headla_revisions", "headla_schedules"];
    assert_eq!(
        forgets,
        once_for_each_collection.map(|table| (table.to_string(), 2))
    );
}
