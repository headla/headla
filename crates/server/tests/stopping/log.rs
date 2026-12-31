//! A stop in order writes no warning to the log (issue #1684), also when it comes while the worker is at the end of a look at the queue.
//!
//! Closest test: `a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c`, which reads only the exit code and the start line.
//! It cannot be extended: the worker drops its look at the queue only when the stop comes during its commit, which lasts microseconds,
//! so this test makes that commit slow.

use super::common::running::{files_of, Running, START};
use super::common::wait::{held, until_async};
use headla_jobs::{Job, Queue};
use headla_testkit::Env;
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use std::time::Duration;

/// The lock the test holds while the commit of a look at the queue waits for it.
const LOCK: i64 = 1684;
/// Milliseconds between the stop and the end of the commit: the stop has begun, and the process is still there.
const DELAY: u64 = 3;

/// A job nobody handles: the look at the queue finds it, which is all the test needs.
#[derive(Serialize, Deserialize)]
struct Waiting;

impl Job for Waiting {
    const NAME: &'static str = "test.waiting";
}

/// The lines of the log after the shutdown event that are warnings or errors.
fn warned_after_the_stop(said: &[String]) -> Vec<&String> {
    let stop = said.iter().position(|l| l.contains("sys_shutdown"));
    let after = &said[stop.expect("the log has the shutdown event")..];
    after
        .iter()
        .filter(|l| l.contains("WARN") || l.contains("ERROR"))
        .collect()
}

/// Make the commit of every look of this project's workers at the queue wait for the test: a trigger that waits for an advisory lock when the transaction ends.
async fn slow_commits(env: &Env, queue: &str) {
    let schema = &env.schema;
    for sql in [
        format!("CREATE FUNCTION {schema}.wait_at_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock({LOCK}); RETURN NULL; END $$"),
        format!("CREATE CONSTRAINT TRIGGER slow_commit AFTER UPDATE ON apalis.jobs DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (NEW.status = 'Queued' AND NEW.job_type = '{queue}') EXECUTE FUNCTION {schema}.wait_at_commit()"),
    ] {
        let made = sqlx::query(AssertSqlSafe(sql)).execute(&env.db.pool).await;
        made.expect("the slow commit is made");
    }
}

/// Wait until the commit of the process called `name` waits for the lock of the test.
async fn commit_waits(env: &Env, name: &str) -> bool {
    until_async(START.as_secs(), || async {
        let waits: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM pg_locks l JOIN pg_stat_activity a USING (pid)
             WHERE a.datname = current_database() AND a.application_name = $1 AND l.locktype = 'advisory' AND NOT l.granted AND l.objid = $2)",
        )
        .bind(name)
        .bind(LOCK as i32)
        .fetch_one(&env.db.pool)
        .await
        .expect("the locks can be read");
        held(waits)
    })
    .await
}

#[tokio::test]
async fn a_stop_in_order_logs_no_warning_also_at_the_end_of_a_look_at_the_queue() {
    headla_testkit::with_env(true, |env| async move {
        let args = ["serve", "--port", "0"];
        let quiet = Running::start(&args, &env.schema, &[]);
        let ended = quiet.stopped_by("-INT");
        assert_eq!(warned_after_the_stop(&ended.said), Vec::<&String>::new());

        // The queue of the project the binary serves: `queue_of` of the test's own connection does not know the schema.
        let queue = format!("headla:{}", env.schema);
        slow_commits(&env, &queue).await;
        let waiting = Queue::new(env.db.queue_pool(), queue.clone());
        waiting.enqueue(&Waiting).await.expect("the job is queued");
        let mut holder = env.db.pool.acquire().await.expect("a connection");
        let lock = sqlx::query("SELECT pg_advisory_lock($1)").bind(LOCK);
        lock.execute(&mut *holder).await.expect("the lock is taken");
        let busy = Running::start(&args, &env.schema, &[]);
        assert!(commit_waits(&env, &busy.name).await, "no commit waits");
        busy.signal("-INT");
        // The look at the queue is given up in the middle of its commit; the commit ends while the process still stops.
        tokio::time::sleep(Duration::from_millis(DELAY)).await;
        let unlock = sqlx::query("SELECT pg_advisory_unlock($1)").bind(LOCK);
        unlock
            .execute(&mut *holder)
            .await
            .expect("the lock is given back");
        let ended = busy.ended();
        assert_eq!(ended.status.code(), Some(0), "{}", ended.status);
        assert_eq!(warned_after_the_stop(&ended.said), Vec::<&String>::new());
        // The trigger and the job are in the schema `apalis`, which every project of the database shares.
        let drop_trigger = sqlx::query("DROP TRIGGER slow_commit ON apalis.jobs");
        drop_trigger
            .execute(&env.db.pool)
            .await
            .expect("the trigger goes");
        let delete = sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1");
        delete
            .bind(&queue)
            .execute(&env.db.pool)
            .await
            .expect("the job goes");
        let _ = std::fs::remove_dir_all(files_of(&env.schema));
    })
    .await;
}
