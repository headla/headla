//! The queue against real PostgreSQL: retries with backoff, the failed list and
//! retrying from it, delays, one-time keys and graceful stop. Nothing here waits for a time: each step waits for a condition and a
//! failure says what the queue and the counters held (issue #173).

mod common;

use common::{counting, fast, queue, rows, until_async, Flaky};
use headla_core::queue_name;
use headla_jobs::{start, Job, JobContext, JobError, Queue, Queued, Registry};
use headla_testkit::with_env;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[tokio::test]
async fn a_job_that_fails_twice_then_succeeds() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let attempts = Arc::new(Mutex::new(vec![]));
        let seen = attempts.clone();
        let registry = Arc::new(
            Registry::new().on::<Flaky, _, _>(move |job, ctx: JobContext| {
                let seen = seen.clone();
                async move {
                    let mut runs = seen.lock().map_err(JobError::fatal)?;
                    runs.push((ctx.attempt, ctx.max_attempts));
                    if runs.len() as u32 <= job.fail_times {
                        Err(JobError::retry("not yet"))
                    } else {
                        Ok(())
                    }
                }
            }),
        );
        queue.enqueue(&Flaky { fail_times: 2 }).await.unwrap();
        let workers = start(&queue, registry, vec![], &fast());
        // The job is Done once it has run three times: a fourth run would have to come before that.
        let done = until_async(|| async {
            rows(&env, &queue)
                .await
                .first()
                .is_some_and(|r| r.0 == "Done")
        })
        .await;
        workers.stop().await;
        let runs = attempts.lock().map(|a| a.clone()).unwrap_or_default();
        assert!(
            done,
            "never Done: runs {runs:?}, rows {:?}",
            rows(&env, &queue).await
        );
        assert_eq!(
            runs,
            vec![(1, 4), (2, 4), (3, 4)],
            "three runs, then it stopped"
        );
        let jobs = rows(&env, &queue).await;
        assert_eq!(jobs, vec![("Done".to_string(), 3, 4)]);
    })
    .await;
}

/// Do all the finished jobs of the queue have `done_at` at or after `run_at`, by the clock of the database? (None when none is done.)
async fn never_early(env: &headla_testkit::Env, queue: &Queue) -> Option<bool> {
    sqlx::query_scalar(
        "SELECT bool_and(done_at >= run_at) FROM apalis.jobs WHERE job_type = $1 AND status = 'Done'",
    )
    .bind(queue.name())
    .fetch_one(&env.db.pool)
    .await
    .unwrap_or(None)
}

#[tokio::test]
async fn a_delayed_job_waits_and_a_key_queues_it_once() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let (runs, registry) = counting(|| Ok(()));
        let job = Flaky { fail_times: 0 };
        // One job far in the future (it must still be waiting when the test ends), one a second ahead (it must run, and not early),
        // and one now, queued twice under one key. No assertion depends on how long a step took.
        queue
            .enqueue_in(&job, Duration::from_secs(3600))
            .await
            .unwrap();
        queue
            .enqueue_in(&job, Duration::from_secs(1))
            .await
            .unwrap();
        let first = queue
            .enqueue_once(&job, "once", Duration::ZERO)
            .await
            .unwrap();
        let second = queue
            .enqueue_once(&job, "once", Duration::ZERO)
            .await
            .unwrap();
        assert_eq!((first, second), (Queued::New, Queued::Duplicate));
        let workers = start(&queue, registry, vec![], &fast());
        let ran = until_async(|| async { runs.load(Ordering::SeqCst) >= 2 }).await;
        workers.stop().await;
        let jobs = rows(&env, &queue).await;
        assert!(ran, "the jobs that were due never ran: rows {jobs:?}");
        let mut states: Vec<&str> = jobs.iter().map(|r| r.0.as_str()).collect();
        states.sort_unstable();
        assert_eq!(
            states,
            ["Done", "Done", "Pending"],
            "the key made one job, the far one still waits: {jobs:?}"
        );
        assert_eq!(
            runs.load(Ordering::SeqCst),
            2,
            "the job an hour ahead did not run"
        );
        assert_eq!(
            never_early(&env, &queue).await,
            Some(true),
            "no job finished before its time"
        );
    })
    .await;
}

#[tokio::test]
async fn stopping_lets_a_running_job_finish_first() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let started = Arc::new(AtomicU32::new(0));
        let (begun, finished) = (started.clone(), Arc::new(AtomicU32::new(0)));
        let end = finished.clone();
        let registry = Arc::new(Registry::new().on::<Flaky, _, _>(move |_, _| {
            let (begun, end) = (begun.clone(), end.clone());
            async move {
                begun.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(800)).await;
                end.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }));
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        let workers = start(&queue, registry, vec![], &fast());
        // Wait for the condition (the job is running), however long a loaded machine takes, and say what there was if it never is.
        let running = until_async(|| async { started.load(Ordering::SeqCst) >= 1 }).await;
        let before = rows(&env, &queue).await;
        assert!(running, "the job never started: rows {before:?}");
        workers.stop().await;
        // What the stop guarantees: the job that was running has finished and its result is in the queue.
        let jobs = rows(&env, &queue).await;
        let said = format!(
            "started {}, finished {}, rows before the stop {before:?}, after {jobs:?}",
            started.load(Ordering::SeqCst),
            finished.load(Ordering::SeqCst)
        );
        assert_eq!(
            finished.load(Ordering::SeqCst),
            1,
            "the running job finished before stop returned: {said}"
        );
        assert_eq!(jobs, vec![("Done".to_string(), 1, 4)], "{said}");
    })
    .await;
}

#[tokio::test]
async fn jobs_of_another_project_are_not_run_or_listed() {
    with_env(false, |env| async move {
        let mine = queue(&env);
        let other = Queue::new(env.db.queue_pool(), queue_name(Some("another_project")));
        other.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        mine.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        let (runs, registry) = counting(|| Ok(()));
        let workers = start(&mine, registry, vec![], &fast());
        // The worker has polled once it has run a job of this project; the job of the other project was there to be taken.
        let done = until_async(|| async {
            rows(&env, &mine)
                .await
                .first()
                .is_some_and(|r| r.0 == "Done")
        })
        .await;
        workers.stop().await;
        assert!(
            done,
            "this project's job never ran: rows {:?}",
            rows(&env, &mine).await
        );
        assert_eq!(
            runs.load(Ordering::SeqCst),
            1,
            "only this project's job ran"
        );
        assert_eq!(
            rows(&env, &other).await,
            vec![("Pending".to_string(), 0, 4)]
        );
        let (list, total) = env
            .repos
            .jobs
            .list(&headla_core::JobFilter {
                limit: 10,
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(
            (list.len(), total),
            (1, 1),
            "only this project's job is listed"
        );
        sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1")
            .bind(other.name())
            .execute(&env.db.pool)
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test]
async fn the_schema_is_the_one_of_the_pinned_queue_library() {
    // migrations/0001_initial.sql copies the schema of this exact library version.
    // A newer version brings new migrations: refresh the copy, then change these numbers.
    let m = apalis_postgres::PostgresStorage::<()>::migrations();
    let last = m.migrations.iter().map(|m| m.version).max();
    assert_eq!((m.migrations.len(), last), (24, Some(20261019120000)));
    let _ = Flaky::NAME;
}
