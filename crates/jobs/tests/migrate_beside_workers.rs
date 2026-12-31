//! A project that starts (its migration runs) while the workers of another project are busy must not disturb them (issue #173).
//! The `apalis` tables are shared by every project of a database. The migration used to run `CREATE INDEX IF NOT EXISTS` and
//! `DROP TRIGGER IF EXISTS` on them again for each new project; both lock the table before they look, and those locks met the
//! transactions of the running workers in a cycle: PostgreSQL aborted one side with "deadlock detected", either the new project's
//! migration or the worker's update of a job (which then never read `Done`). This test starts projects one after another while a
//! worker runs jobs, and fails for a deadlock in either place or a job that is not `Done`.

mod common;

use common::{fast, queue, rows, until_async, Flaky};
use headla_jobs::{start, Registry};
use headla_testkit::{with_env, Env};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Start and close `n` projects, one after another; the errors, if any.
async fn projects(n: usize) -> Vec<String> {
    let mut errors = vec![];
    for _ in 0..n {
        match Env::new(false).await {
            Ok(env) => env.close().await,
            Err(e) => errors.push(e),
        }
    }
    errors
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_project_that_starts_does_not_abort_the_jobs_of_a_running_project() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let ran = Arc::new(AtomicU32::new(0));
        let count = ran.clone();
        let registry = Arc::new(Registry::new().on::<Flaky, _, _>(move |_, _| {
            let count = count.clone();
            async move {
                tokio::time::sleep(Duration::from_millis(2)).await;
                count.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }));
        let workers = start(&queue, registry, vec![], &fast());
        let starting = tokio::spawn(projects(12));
        const JOBS: u32 = 120;
        for _ in 0..JOBS {
            queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
            tokio::time::sleep(Duration::from_millis(3)).await;
        }
        let errors = starting.await.unwrap_or_default();
        let all_done = until_async(|| async {
            let jobs = rows(&env, &queue).await;
            jobs.len() as u32 == JOBS && jobs.iter().all(|r| r.0 == "Done")
        })
        .await;
        workers.stop().await;
        let jobs = rows(&env, &queue).await;
        let not_done: Vec<_> = jobs.iter().filter(|r| r.0 != "Done").take(3).collect();
        assert_eq!(
            errors,
            Vec::<String>::new(),
            "a project could not start beside the workers"
        );
        assert!(
            all_done && ran.load(Ordering::SeqCst) == JOBS,
            "{} of {JOBS} jobs ran; {} rows; not done: {not_done:?}",
            ran.load(Ordering::SeqCst),
            jobs.len()
        );
    })
    .await;
}
