//! Waiting until another connection waits for a table: included by `#[path]` from the tests that hold a table while something else
//! runs (`decimal_locks.rs`, `access_policies.rs`).

use sqlx::PgPool;
use std::time::Duration;

/// How long a test waits for a start to reach its lock: a start that connects and reads the schema on a busy server (load of twice
/// the cores) needs far more than 10 s. A wait that can not end still fails, only later. A limit around several waits is made from it.
pub const WAIT: Duration = Duration::from_secs(60);

/// Wait until a connection waits for its lock on `table`.
pub async fn someone_waits_for(pool: &PgPool, table: &str) {
    waiting_for(pool, table, 1).await;
}

/// Wait until `n` connections wait for their locks on `table`.
pub async fn waiting_for(pool: &PgPool, table: &str, n: i64) {
    let waiting =
        "SELECT count(DISTINCT pid) FROM pg_locks WHERE NOT granted AND relation = $1::regclass";
    let deadline = tokio::time::Instant::now() + WAIT;
    let mut found = 0;
    while tokio::time::Instant::now() < deadline {
        found = sqlx::query_scalar(waiting)
            .bind(table)
            .fetch_one(pool)
            .await
            .unwrap();
        if found >= n {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{found} of {n} connections waited for {table} within {WAIT:?}");
}
