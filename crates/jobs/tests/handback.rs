//! Stopping hands back what the worker took and did not finish (issue #173). A worker fetches jobs ahead of running them (the job
//! is `Queued` and locked by the worker's name). When it stops with such a job in hand, the row used to stay locked by a worker
//! that was gone, and no other worker took it until the queue library's orphan window ended (minutes): a scheduled tick was
//! missed and the test of the schedule saw a queue that never drained. `Workers::stop` now puts those rows back.

mod common;

use common::{fast, queue, until_async, Flaky};
use headla_jobs::{start, Registry};
use headla_testkit::{with_env, Env};
use std::sync::Arc;

/// Insert a job row as if a worker had fetched it: `Queued`, locked by `by`.
async fn taken_by(env: &Env, queue_name: &str, by: &str, id: &str) {
    sqlx::query(
        "INSERT INTO apalis.jobs (job, id, job_type, status, lock_by, lock_at, max_attempts)
         VALUES ('{}'::bytea, $1, $2, 'Queued', $3, now(), 4)",
    )
    .bind(id)
    .bind(queue_name)
    .bind(by)
    .execute(&env.db.pool)
    .await
    .unwrap();
}

/// (status, locked by) of the job `id`.
async fn state_of(env: &Env, id: &str) -> (String, Option<String>) {
    sqlx::query_as("SELECT status, lock_by FROM apalis.jobs WHERE id = $1")
        .bind(id)
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

async fn registered(env: &Env, name: &str) -> bool {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM apalis.workers WHERE id = $1")
        .bind(name)
        .fetch_one(&env.db.pool)
        .await
        .unwrap_or(0)
        > 0
}

#[tokio::test]
async fn a_job_the_worker_took_and_did_not_run_goes_back_to_the_queue_when_it_stops() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let registry = Arc::new(Registry::new().on::<Flaky, _, _>(|_, _| async { Ok(()) }));
        let workers = start(&queue, registry, vec![], &fast());
        let name = workers.name().to_string();
        let up = until_async(|| async { registered(&env, &name).await }).await;
        assert!(up, "the worker never registered as {name}");
        // One job in this worker's hand, one in the hand of a worker that is still running somewhere else.
        sqlx::query("INSERT INTO apalis.workers (id, worker_type, storage_name) VALUES ('another-worker', 'x', 'x') ON CONFLICT DO NOTHING")
            .execute(&env.db.pool)
            .await
            .unwrap();
        taken_by(&env, queue.name(), &name, "01HANDBACKMINE0000000000000").await;
        taken_by(&env, queue.name(), "another-worker", "01HANDBACKOTHER000000000000").await;
        workers.stop().await;
        assert_eq!(state_of(&env, "01HANDBACKMINE0000000000000").await, ("Pending".to_string(), None));
        assert_eq!(
            state_of(&env, "01HANDBACKOTHER000000000000").await,
            ("Queued".to_string(), Some("another-worker".to_string())),
            "a job another worker holds is not touched"
        );
        sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1")
            .bind(queue.name())
            .execute(&env.db.pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM apalis.workers WHERE id = 'another-worker'")
            .execute(&env.db.pool)
            .await
            .unwrap();
    })
    .await;
}
