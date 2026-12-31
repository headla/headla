//! Tests of the waits for job workers and for changes blocked on a lock.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

// The closest existing test is `the_wait_ends_when_the_condition_holds_and_returns_what_was_found` in
// `crates/check/src/wait.rs`: it lives in the self-test binary, which the integration tests cannot use,
// and it does not cover a wait that panics with the count it saw, so it cannot be extended.
#[tokio::test]
async fn the_wait_returns_as_soon_as_enough_items_are_there() {
    let looks = AtomicUsize::new(0);
    let got = at_least("mails", 2, Duration::from_secs(5), || {
        vec!["a"; looks.fetch_add(1, Ordering::SeqCst)]
    })
    .await;
    assert_eq!(got, ["a", "a"]);
    assert_eq!(looks.load(Ordering::SeqCst), 3);
}

#[tokio::test]
#[should_panic(expected = "expected 2 mails within 200 ms, got 1 after ")]
async fn too_few_items_at_the_limit_fail_with_the_count() {
    at_least("mails", 2, Duration::from_millis(200), || vec!["a"]).await;
}

/// The panic text of `run`, which must panic.
async fn panic_text(run: impl Future<Output = ()> + Send + 'static) -> String {
    let Err(e) = tokio::spawn(run).await else {
        panic!("the wait did not panic")
    };
    let payload = e.into_panic();
    payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_else(|| format!("{payload:?}"))
}

/// The milliseconds a timeout panic reports after "after ".
fn waited_ms(text: &str) -> u128 {
    let rest = text.split(" after ").nth(1).unwrap_or_default();
    let ms = rest.split(" ms").next().unwrap_or_default();
    ms.parse()
        .unwrap_or_else(|_| panic!("no elapsed time in: {text}"))
}

// The closest existing test is `too_few_items_at_the_limit_fail_with_the_count` above: `should_panic` matches a
// fixed text, and the time this wait really took varies from run to run, so it cannot be extended (issue #738).
#[tokio::test]
async fn a_timeout_reports_the_time_really_waited_not_a_rounded_limit() {
    let text = panic_text(async {
        at_least("mails", 2, Duration::from_millis(200), || vec!["a"]).await;
    })
    .await;
    let ms = waited_ms(&text);
    assert!((200..5000).contains(&ms), "{text}");
}

// The closest existing test is `too_few_items_at_the_limit_fail_with_the_count` above: it waits on a closure, while
// this wait reads the database's lock table and needs a test database, so it cannot be extended.
#[tokio::test]
#[should_panic(
    expected = "expected 1 backend waiting behind this transaction within 300 ms, got 0 after "
)]
async fn wait_for_lock_waiters_fails_when_nobody_waits() {
    crate::with_env(false, |env| async move {
        let mut held = env.db.pool.begin().await.unwrap_or_else(|e| panic!("{e}"));
        wait_for_lock_waiters(&mut held, 1, Duration::from_millis(300)).await;
    })
    .await;
}

// The closest existing test is `wait_for_lock_waiters_fails_when_nobody_waits` above: it has no other backend at
// all, while this one needs a writer blocked on the gate that is not one of the changes under test (issue #738).
#[tokio::test]
async fn a_writer_that_is_not_a_change_under_test_does_not_release_the_gate() {
    crate::with_env(false, |env| async move {
        let pool = env.db.pool.clone();
        let mut gate = pool.begin().await.unwrap_or_else(|e| panic!("{e}"));
        let row = "SELECT id FROM headla_settings WHERE id = 1 FOR UPDATE";
        sqlx::query(row)
            .execute(&mut *gate)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let mut writer = pool.acquire().await.unwrap_or_else(|e| panic!("{e}"));
        let writer_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *writer)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let write = tokio::spawn(async move {
            let job = "UPDATE headla_settings SET id = id WHERE id = 1";
            sqlx::query(job).execute(&mut *writer).await.map(|_| ())
        });
        wait_for_lock_waiters(&mut gate, 1, LOCKS).await;
        // The change under test: a backend that never waits on the gate.
        let mut change = pool.acquire().await.unwrap_or_else(|e| panic!("{e}"));
        let change_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *change)
            .await
            .unwrap_or_else(|e| panic!("{e}"));
        let text = panic_text(async move {
            wait_for_lock_waiters_among(&mut gate, 1, &[change_pid], Duration::from_millis(300))
                .await;
        })
        .await;
        assert!(text.contains("got 0 after "), "{text}");
        assert!(
            text.contains(&format!(" by {writer_pid}")),
            "the writer's lock is listed: {text}"
        );
        write
            .await
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_else(|e| panic!("{e}"));
    })
    .await;
}

/// The first two people of the demo content.
async fn two_people(pool: &sqlx::PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT id::text FROM headla_users ORDER BY id LIMIT 2")
        .fetch_all(pool)
        .await
        .unwrap_or_else(|e| panic!("{e}"))
}

/// One transaction that takes the row of `person`, waits `pause`, notes in `read` that it has read, then writes the
/// gate row and commits, as a change or a job of the server does.
async fn person_then_gate(
    pool: sqlx::PgPool,
    person: String,
    pause: Duration,
    read: Arc<AtomicBool>,
) {
    let mut tx = pool.begin().await.unwrap_or_else(|e| panic!("{e}"));
    sqlx::query("SELECT id FROM headla_users WHERE id = $1 FOR UPDATE")
        .bind(person)
        .execute(&mut *tx)
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    tokio::time::sleep(pause).await;
    read.store(true, Ordering::SeqCst);
    sqlx::query("UPDATE headla_settings SET id = id WHERE id = 1")
        .execute(&mut *tx)
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    tx.commit().await.unwrap_or_else(|e| panic!("{e}"));
}

/// Whether the row of `person` is still locked, looked at from a task of its own so the look is no change's backend.
async fn still_locked(pool: sqlx::PgPool, person: String) -> bool {
    let look = tokio::spawn(async move {
        let mut tx = pool.begin().await.unwrap_or_else(|e| panic!("{e}"));
        let row = "SELECT id FROM headla_users WHERE id = $1 FOR UPDATE NOWAIT";
        match sqlx::query(row).bind(person).execute(&mut *tx).await {
            Ok(_) => false,
            Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some("55P03") => true,
            Err(e) => panic!("{e}"),
        }
    });
    look.await.unwrap_or_else(|e| panic!("{e}"))
}

// The closest existing test is `a_writer_that_is_not_a_change_under_test_does_not_release_the_gate` above: it drives
// `wait_for_lock_waiters_among` alone with a pid it names, while this one drives `overlapping` itself with a job that waits
// on a person's row and then on the gate row, so it cannot be extended (issue #846). The job and the first change wait
// behind the people's rows while the second change has not reached its person's row yet: a first wait that counted any two
// waiters would let go of the rows then. The job and the first change reach the gate at once, the second change a second
// later: a gate that opened on any two waiters would let the first change commit before the second one has read.
#[tokio::test]
async fn a_job_on_the_same_rows_does_not_stand_in_for_a_change() {
    crate::with_env(true, |env| async move {
        let pool = env.db.pool.others.clone();
        let people = two_people(&pool).await;
        let (none, second_read) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let first = async {
            // A job of the server runs in a task of its own, so it is not a change under test.
            let job = tokio::spawn(person_then_gate(
                pool.clone(),
                people[0].clone(),
                Duration::ZERO,
                none.clone(),
            ));
            person_then_gate(
                pool.clone(),
                people[0].clone(),
                Duration::ZERO,
                none.clone(),
            )
            .await;
            let seen = second_read.load(Ordering::SeqCst);
            job.await.unwrap_or_else(|e| panic!("{e}"));
            seen
        };
        let pause = Duration::from_secs(1);
        let second = async {
            tokio::time::sleep(pause).await;
            let locked = still_locked(pool.clone(), people[1].clone()).await;
            person_then_gate(pool.clone(), people[1].clone(), pause, second_read.clone()).await;
            locked
        };
        let (seen, locked) = overlapping(&pool, &[&people[0], &people[1]], first, second).await;
        assert!(
            locked,
            "the people's rows were let go before the second change waited behind them"
        );
        assert!(
            seen,
            "the first change committed before the second one had read"
        );
    })
    .await;
}

/// Run `sql` (made by the test, never from input) on `conn`.
async fn run(conn: &mut sqlx::PgConnection, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(conn)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// Run `body` with a new role named `role`, and drop the role afterwards, also when `body` panics: a role belongs to
/// the whole database server, not to the test's schema.
async fn with_role<F: Future<Output = ()>>(pool: &sqlx::PgPool, role: &str, body: F) {
    let mut conn = pool.acquire().await.unwrap_or_else(|e| panic!("{e}"));
    run(&mut conn, &format!("CREATE ROLE \"{role}\"")).await;
    let outcome = futures::FutureExt::catch_unwind(std::panic::AssertUnwindSafe(body)).await;
    run(&mut conn, &format!("DROP ROLE \"{role}\"")).await;
    if let Err(p) = outcome {
        std::panic::resume_unwind(p);
    }
}

// The closest existing test is `wait_for_lock_waiters_fails_when_nobody_waits` above: it reads only the panic text, while
// this one needs a backend that waits on a role, and so holds no lock on anything of this database, and looks for that
// backend's own pid among the other waiters: the tests share one database, so a count alone could come from another
// test (issue #846).
#[tokio::test]
async fn a_waiter_without_a_lock_in_this_database_is_counted_as_another_lock() {
    crate::with_env(false, |env| async move {
        let pool = env.db.pool.clone();
        let role = format!("{}_waiter", env.schema);
        let comment = format!("COMMENT ON ROLE \"{role}\" IS 'waited for'");
        with_role(&pool, &role, async {
            let mut first = pool.begin().await.unwrap_or_else(|e| panic!("{e}"));
            run(&mut first, &comment).await;
            let mut second = pool.begin().await.unwrap_or_else(|e| panic!("{e}"));
            let waiter_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *second)
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            let comment = comment.clone();
            let waiter = tokio::spawn(async move {
                run(&mut second, &comment).await;
                second.rollback().await
            });
            wait_for_lock_waiters(&mut first, 1, LOCKS).await;
            let mut held = pool.begin().await.unwrap_or_else(|e| panic!("{e}"));
            let (_, _, others) = look(&mut held, None).await;
            first.rollback().await.unwrap_or_else(|e| panic!("{e}"));
            waiter
                .await
                .unwrap_or_else(|e| panic!("{e}"))
                .unwrap_or_else(|e| panic!("{e}"));
            assert!(
                others.contains(&waiter_pid),
                "{waiter_pid} not among {others:?}"
            );
        })
        .await;
    })
    .await;
}

// The closest existing test is `a_job_on_the_same_rows_does_not_stand_in_for_a_change` above: it drives two changes and a job, while
// this one shows what a single change has read before the other transaction commits and what it reads after its lock (issue #1111).
#[tokio::test]
async fn a_change_beside_an_open_one_reads_the_old_row_and_locks_the_new_one() {
    crate::with_env(false, |env| async move {
        let pool = env.db.pool.clone();
        let read = "SELECT project_name FROM headla_settings WHERE id = 1";
        let change = async {
            let old: String = sqlx::query_scalar(read).fetch_one(&pool).await.unwrap();
            let locked = "SELECT project_name FROM headla_settings WHERE id = 1 FOR UPDATE";
            let new: String = sqlx::query_scalar(locked).fetch_one(&pool).await.unwrap();
            (old, new)
        };
        let other = "UPDATE headla_settings SET project_name = 'Renamed' WHERE id = 1";
        let (old, new) = beside(&pool, other, change).await;
        assert_ne!(old, "Renamed");
        assert_eq!(new, "Renamed");
    })
    .await;
}
