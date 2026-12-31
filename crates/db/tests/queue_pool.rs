//! The pool of the job queue library does not send what a connection was given back with (issue #1684): a
//! transaction cut in the middle leaves a `ROLLBACK` queued on its connection, and sent after PostgreSQL ended the transaction itself it
//! makes the server warn "there is no transaction in progress".
//!
//! A file of its own: the closest test, `both_pools_wait_five_seconds_for_a_connection_and_the_queue_has_its_own_path` in
//! `request_time.rs`, looks at the options of the queue pool, and that file has no room left (300 lines).

mod common;

use headla_db::Db;
use sqlx::Connection;
use std::time::{Duration, Instant};

/// Wait until the pool has `n` connections, all idle: a connection is given back, or closed, a moment after its owner let go.
async fn settles_at(pool: &sqlx::PgPool, n: u32) -> bool {
    let at = |p: &sqlx::PgPool| p.size() == n && p.num_idle() == n as usize;
    let end = Instant::now() + Duration::from_secs(20);
    while !at(pool) && Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    at(pool)
}

#[tokio::test]
async fn a_connection_with_a_queued_rollback_is_replaced_and_one_that_is_clean_is_kept() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_queue_pool_{}", std::process::id());
    let connected = Db::connect(&common::config(&schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    let pool = db.queue_pool();

    // A look that ends with its commit: its connection waits for the next one.
    let mut done = pool.begin().await.unwrap();
    sqlx::query("SELECT 1").execute(&mut *done).await.unwrap();
    done.commit().await.unwrap();
    assert!(
        settles_at(&pool, 1).await,
        "a clean connection was not kept"
    );

    // A look that is dropped: its rollback is queued, and its connection is replaced by a new one without the queue being sent (the
    // old backend ends when its socket closes, and sees no `ROLLBACK` after its cut `COMMIT`).
    let mut cut = pool.begin().await.unwrap();
    let old: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *cut)
        .await
        .unwrap();
    drop(cut);
    assert!(
        settles_at(&pool, 1).await,
        "the connection was not replaced"
    );
    let mut next = pool.acquire().await.unwrap();
    assert!(!next.should_flush(), "something is still to be sent");
    let new: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *next)
        .await
        .unwrap();
    assert_ne!(old, new, "the connection with the queued rollback was kept");
    drop(next);
    db.drop_schema().await;
}
