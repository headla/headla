//! Waiting until another transaction is blocked, so a test of two changes at once proves that they overlap. Included by `#[path]` from
//! `deleted_field_reasons.rs`, `draft_saves.rs`, `password_basis.rs`, `permission_turns.rs`, `permission_writes.rs`,
//! `policy_rebuilds.rs`, `role_list.rs`, `session_use.rs` and `settings_rows.rs`.

use headla_db::Tx;
use std::time::{Duration, Instant};

/// The backends that wait for the transaction that runs this query, directly or behind another one that does.
const WAITING: &str = "WITH RECURSIVE behind(pid) AS (SELECT pg_backend_pid() UNION
       SELECT l.pid FROM pg_locks l JOIN behind b ON b.pid = ANY(pg_blocking_pids(l.pid)) WHERE NOT l.granted)
     SELECT count(*) - 1 FROM behind";

/// Wait until `n` backends wait for `gate`, or until `done`; fails after 30 s.
pub async fn until_waiting(gate: &mut Tx, n: i64, done: impl Fn() -> bool) {
    let start = Instant::now();
    loop {
        let found = sqlx::query_scalar::<_, i64>(WAITING).fetch_one(&mut **gate);
        let found = found.await.expect("the locks");
        if found >= n || done() {
            return;
        }
        let waited = start.elapsed();
        assert!(waited.as_secs() < 30, "{found} of {n} wait for the gate");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
