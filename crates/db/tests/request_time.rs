//! The time limit of a request's queries in the database crate itself (issue #1491): every statement of a request has it, one
//! outside a request has not, an export has it for its wait for a lock, and a change of the data model takes its time (issue #1583). The tests over HTTP are in
//! `crates/api/tests/query_time.rs`; the merge gate's mutation testing runs only the tests of the crate it mutates (here `headla-db`).
//!
//! The closest test is `a_token_a_draft_and_the_collection_order_go_through_the_shared_row_loops` in `repository_rows.rs`, which calls some of
//! the same reads. It cannot be extended: here every table is locked while the reads run, and the database has a short limit.

mod common;

use headla_core::*;
use headla_db::*;
use std::future::Future;
use std::time::{Duration, Instant};

/// Long enough for the `BEGIN` and the claims on a busy machine.
const LIMIT: Duration = Duration::from_millis(700);

/// A database in a schema of its own with [`LIMIT`] and the table `slow_notes`; None when the tests that need a database are skipped.
async fn slow_notes(name: &str) -> Option<Db> {
    slow_notes_within(name, LIMIT).await
}

/// The same with a limit of the test's own.
async fn slow_notes_within(name: &str, request_limit: Duration) -> Option<Db> {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return None;
    }
    let schema = format!("headla_it_{name}_{}", std::process::id());
    let cfg = DbConfig {
        request_limit,
        ..common::config(&schema)
    };
    let connected = Db::connect(&cfg).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let sql = "CREATE TABLE slow_notes (id bigserial PRIMARY KEY, title text)";
    sqlx::query(sql).execute(&db.pool).await.unwrap();
    Some(db)
}

const LIMITS: &str = "SELECT current_setting('statement_timeout'), current_setting('lock_timeout')";

/// The limits PostgreSQL has for a statement and for its wait for a lock, on the pool and in a transaction of `caller`.
async fn limits(db: &Db, caller: &Caller) -> ApiResult<[(String, String); 2]> {
    let on_pool = sqlx::query_as(LIMITS).fetch_one(&db.pool).await.unwrap();
    let mut tx = db.request_tx(caller).await?;
    let in_tx = sqlx::query_as(LIMITS).fetch_one(&mut *tx).await.unwrap();
    Ok([on_pool, in_tx])
}

/// What a read answered, by its code; `None` when it found its answer. A read that nothing ends would wait behind the locks of the test for
/// ever, so it is given up after a while.
async fn code<T>(read: impl Future<Output = ApiResult<T>>) -> Option<&'static str> {
    match tokio::time::timeout(LIMIT * 20, in_request(read)).await {
        Ok(answer) => answer.err().map(|e| e.code()),
        Err(_) => Some("nothing ended it"),
    }
}

/// Closest test: the next one, about the time of a statement; this is the time before a connection is free, which no statement shows.
#[tokio::test]
async fn both_pools_wait_five_seconds_for_a_connection_and_the_queue_has_its_own_path() {
    let Some(db) = slow_notes("wait").await else {
        return;
    };
    let queue = db.queue_pool();
    for pool in [&db.pool, &queue] {
        assert_eq!(pool.options().get_acquire_timeout(), Duration::from_secs(5));
    }
    let path: String = sqlx::query_scalar("SHOW search_path")
        .fetch_one(&queue)
        .await
        .unwrap();
    assert_eq!(path, "apalis, public");
    db.drop_schema().await;
}

#[tokio::test]
async fn only_the_transactions_of_a_request_have_the_limit() {
    let Some(db) = slow_notes("limit").await else {
        return;
    };
    let mut found = vec![];
    for caller in [Caller::anon(), Caller::system(None)] {
        found.push([
            in_request(limits(&db, &caller)).await.unwrap(),
            in_request(in_long_read(limits(&db, &caller)))
                .await
                .unwrap(),
            limits(&db, &caller).await.unwrap(),
        ]);
    }
    // More transactions at once than there are idle connections: a new one has the limit too.
    let fresh = in_request(async {
        let mut open = vec![];
        for _ in 0..POOL_SIZE {
            open.push(db.begin().await.unwrap());
        }
        let mut found = vec![];
        for tx in &mut open {
            let limit = sqlx::query_as::<_, (String, String)>(LIMITS);
            found.push(limit.fetch_one(&mut **tx).await.unwrap().0);
        }
        found
    });
    let fresh = fresh.await;
    db.drop_schema().await;
    let both = |statement: &str, lock: &str| {
        let one = (statement.to_string(), lock.to_string());
        [one.clone(), one]
    };
    let want = [both("700ms", "0"), both("0", "700ms"), both("0", "0")];
    assert_eq!(found, [want.clone(), want]);
    assert_eq!(fresh, ["700ms"; POOL_SIZE as usize]);
}

#[tokio::test]
async fn the_system_reads_of_a_request_end_at_the_limit() {
    let Some(db) = slow_notes("reads").await else {
        return;
    };
    let items = PgItemRepository { db: db.clone() };
    let activity = PgActivityRepository { db: db.clone() };
    let revisions = PgRevisionRepository { db: db.clone() };
    let tokens = PgApiTokenRepository { db: db.clone() };
    let model = PgSchemaRepository { db: db.clone() };
    let sessions = PgSessionRepository { db: db.clone() };
    let roles = PgRoleRepository { db: db.clone() };
    let audit = Audit::new(&Caller::system(None), "update", "roles", "none");
    let jobs = PgJobRepository {
        db: db.clone(),
        queue: queue_name(db.pg_schema.as_deref()),
    };
    let every_job = JobFilter {
        state: None,
        name: None,
        limit: 5,
        offset: 0,
    };
    let no_table = code(items.single_item_id("no_such_table")).await;
    let mut held = db.begin().await.unwrap();
    let lock = "LOCK TABLE slow_notes, headla_activity, headla_revisions, headla_api_tokens, headla_sessions, headla_roles, apalis.jobs IN ACCESS EXCLUSIVE MODE";
    sqlx::query(lock).execute(&mut *held).await.unwrap();
    let newest = ActivityQuery {
        limit: 5,
        ..Default::default()
    };
    let ended = [
        code(items.has_items("slow_notes")).await,
        code(items.single_item_id("slow_notes")).await,
        code(activity.list(&newest)).await,
        code(revisions.list("slow_notes", Key::Number(1), 5, 0)).await,
        code(tokens.list()).await,
        code(model.duplicate_links("slow_notes", "title")).await,
        code(sessions.touch("none", 60.0)).await,
        code(roles.update("none", &RolePatch::default(), audit)).await,
        code(jobs.list(&every_job)).await,
        code(jobs.stats()).await,
        code(in_long_read(items.has_items("slow_notes"))).await,
    ];
    held.rollback().await.unwrap();
    let after = code(items.has_items("slow_notes")).await;
    db.drop_schema().await;
    assert_eq!(ended, [Some("REQUEST_TOOK_TOO_LONG"); 11]);
    assert_eq!(after, None, "the connection reads again");
    assert_eq!(no_table, Some("PERMISSION_DENIED"));
}

/// Issue #1631: only a missing table looks like a collection the caller may not see; a lost connection is said, so a client tries again.
/// The closest test is the one above: it cannot be extended, because its reads end at a limit that is shorter than the wait for a connection
/// to drop.
#[tokio::test]
async fn a_look_up_whose_connection_is_dropped_says_that_the_database_is_away() {
    let Some(db) = slow_notes_within("dropped", REQUEST_LIMIT).await else {
        return;
    };
    let items = PgItemRepository { db: db.clone() };
    let mut held = db.begin().await.unwrap();
    let lock = "LOCK TABLE slow_notes IN ACCESS EXCLUSIVE MODE";
    sqlx::query(lock).execute(&mut *held).await.unwrap();
    let drop_it = async {
        let waiting = "SELECT pg_terminate_backend(pid) FROM pg_locks WHERE NOT granted AND relation = 'slow_notes'::regclass";
        for _ in 0..200 {
            let ended = sqlx::query(waiting).execute(&mut *held).await.unwrap();
            if ended.rows_affected() > 0 {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    };
    let (answer, dropped) = tokio::join!(code(items.single_item_id("slow_notes")), drop_it);
    held.rollback().await.unwrap();
    let after = code(items.single_item_id("slow_notes")).await;
    db.drop_schema().await;
    assert!(dropped, "the look-up waited for the lock");
    assert_eq!(answer, Some("TEMPORARILY_UNAVAILABLE"));
    assert_eq!(after, None, "the next look-up has a new connection");
}

/// A caller who finds every connection in use may try again; a refusal for a missing right would say that they never may. The closest test is
/// the one above: there the read has its connection and waits for a table.
#[tokio::test]
async fn a_read_of_a_single_item_that_finds_no_connection_can_be_tried_again() {
    let Some(db) = slow_notes("busy").await else {
        return;
    };
    let items = PgItemRepository { db: db.clone() };
    let mut open = vec![];
    for _ in 0..POOL_SIZE {
        open.push(db.pool.acquire().await.unwrap());
    }
    let busy = code(items.single_item_id("slow_notes")).await;
    drop(open);
    let after = code(items.single_item_id("slow_notes")).await;
    db.drop_schema().await;
    assert_eq!(busy, Some("TEMPORARILY_UNAVAILABLE"));
    assert_eq!(after, None);
}

/// Every change of the data model waits behind a write that is not finished for longer than the limit, and so does the rebuild of the
/// policies that follows a change of the permissions. The closest test is the one above, about what ends at the limit.
#[tokio::test]
async fn a_change_of_the_data_model_takes_the_time_it_needs_in_a_request() {
    let Some(db) = slow_notes("model").await else {
        return;
    };
    let model = PgSchemaRepository { db: db.clone() };
    let audit = |what: &str| Audit::new(&Caller::system(None), "create", what, "notes");
    let notes = Collection {
        collection: "notes".into(),
        fields: vec![Field::primary_key(), Field::new("title", FieldType::String)],
        ..Default::default()
    };
    let made = code(model.create_collection(&notes, audit("collections"))).await;
    let index = Index {
        name: "notes_title_id".into(),
        fields: vec!["title".into(), "id".into()],
        unique: false,
    };
    let mut ended = vec![];
    for rebuild in [false, true] {
        let mut write = db.begin().await.unwrap();
        let lock = sqlx::query("LOCK TABLE notes IN ROW EXCLUSIVE MODE");
        lock.execute(&mut *write).await.unwrap();
        let change = async {
            let answer = if rebuild {
                code(model.sync_policies()).await
            } else {
                code(model.add_index("notes", &index, audit("indexes"))).await
            };
            (answer, Instant::now())
        };
        let finish = async {
            tokio::time::sleep(LIMIT * 2).await;
            let at = Instant::now();
            write.rollback().await.unwrap();
            at
        };
        let ((answer, done), released) = tokio::join!(change, finish);
        ended.push((answer, done > released));
    }
    db.drop_schema().await;
    assert_eq!(made, None);
    assert_eq!(ended, [(None, true); 2], "the index, then the policies");
}

/// "Is there an item?" stops at the first one, so a new required field is checked in time however many items a collection holds (issue #1603).
/// The closest test is `the_system_reads_of_a_request_end_at_the_limit` above, where the table is locked and nothing is read.
#[tokio::test]
async fn a_large_collection_is_known_to_hold_items_within_the_limit() {
    let Some(db) = slow_notes("any").await else {
        return;
    };
    // Each of the 40 rows takes PostgreSQL a tenth of a second.
    let sql = "CREATE VIEW many_notes AS SELECT id FROM generate_series(1, 40) AS id WHERE pg_sleep(0.1) IS NOT NULL";
    let made = sqlx::query(sql).execute(&db.pool).await;
    let items = PgItemRepository { db: db.clone() };
    let many = in_request(items.has_items("many_notes")).await;
    let none = in_request(items.has_items("slow_notes")).await;
    db.drop_schema().await;
    made.unwrap();
    assert!(many.unwrap(), "the collection with 40 items");
    assert!(!none.unwrap(), "the empty collection");
}
