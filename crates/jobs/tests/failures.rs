//! A job that keeps failing ends in the failed list (not dropped, not run again
//! by itself) and is retried from there; a fatal error is not retried at all.

mod common;

use common::{
    count, counting, fast, jobs_summary, marked, queue, quiet_spell, quiet_spell_within, until,
    until_async, Flaky,
};
use headla_core::JobAction;
use headla_jobs::{start, Job, JobError, Registry, RunConfig};
use headla_testkit::with_env;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn a_job_that_keeps_failing_ends_in_the_failed_list_and_a_retry_runs_it_again() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let runs = Arc::new(AtomicU32::new(0));
        let count = runs.clone();
        // Fails until the third run after the retry (run 5 overall).
        let registry = Arc::new(marked(Registry::new().on::<Flaky, _, _>(move |job, _| {
            let count = count.clone();
            async move {
                let n = count.fetch_add(1, Ordering::SeqCst) + 1;
                if n <= job.fail_times {
                    Err(JobError::retry(format!("run {n} failed")))
                } else {
                    Ok(())
                }
            }
        })));
        queue.enqueue(&Flaky { fail_times: 4 }).await.unwrap();
        let workers = start(&queue, registry, vec![], &fast());
        until(|| runs.load(Ordering::SeqCst) >= 4).await;
        until_async(|| async { env.repos.jobs.list(&failed()).await.unwrap().1 == 1 }).await;
        // A quiet spell that ends once the workers have had their chance: a fifth run by itself would show up here.
        quiet_spell(&env, &queue).await;
        // Four runs (the job's maximum), then it waits in the failed list: it is not dropped
        // and it does not run again by itself.
        assert_eq!(runs.load(Ordering::SeqCst), 4);
        let job = the_failed_job(&env).await;
        // Retry (what the Jobs page does): all runs are back, and this time it succeeds.
        let retried = env.repos.jobs.retry(&job.id, audit()).await.unwrap();
        assert_eq!(retried, JobAction::Done);
        // Wait for the state, not for a fixed time: under load the run count rises well
        // before the worker writes "done".
        let state = || async {
            env.repos
                .jobs
                .get(&job.id)
                .await
                .unwrap()
                .map(|j| (j.state, j.attempts))
        };
        until_async(|| async { state().await.is_some_and(|(s, _)| s == "done") }).await;
        workers.stop().await;
        assert_eq!(runs.load(Ordering::SeqCst), 5);
        assert_eq!(state().await, Some(("done".to_string(), 1)));
        let again = env.repos.jobs.retry(&job.id, audit()).await.unwrap();
        assert_eq!(again, JobAction::WrongState("done".into()));
    })
    .await;
}

/// The one job in the failed list: all four runs used, with the last error.
async fn the_failed_job(env: &headla_testkit::Env) -> headla_core::JobInfo {
    let (list, total) = env.repos.jobs.list(&failed()).await.unwrap();
    assert_eq!(total, 1);
    let job = list[0].clone();
    assert_eq!(
        (job.name.as_str(), job.state.as_str()),
        ("test.flaky", "failed")
    );
    assert_eq!((job.attempts, job.max_attempts), (4, 4));
    assert_eq!(job.error.as_deref(), Some("run 4 failed"));
    job
}

fn failed() -> headla_core::JobFilter {
    headla_core::JobFilter {
        state: Some("failed".into()),
        limit: 50,
        ..Default::default()
    }
}

fn audit() -> headla_core::Audit {
    headla_core::Audit::new(&headla_core::Caller::system(None), "retry", "jobs", "x")
}

#[tokio::test]
async fn a_fatal_error_is_not_retried() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let (runs, registry) = counting(|| Err(JobError::fatal("the payload makes no sense")));
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        let workers = start(&queue, registry, vec![], &fast());
        until(|| runs.load(Ordering::SeqCst) >= 1).await;
        quiet_spell(&env, &queue).await;
        workers.stop().await;
        assert_eq!(runs.load(Ordering::SeqCst), 1, "one run, no retry");
        let (list, _) = env.repos.jobs.list(&failed()).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(
            list[0].error.as_deref(),
            Some("AbortError: the payload makes no sense")
        );
    })
    .await;
}

#[tokio::test]
async fn a_job_without_a_handler_goes_to_the_failed_list() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        let workers = start(&queue, Arc::new(Registry::new()), vec![], &fast());
        // Wait for the failed list, not for a fixed time (issue #998).
        until_async(|| async { env.repos.jobs.list(&failed()).await.unwrap().1 == 1 }).await;
        workers.stop().await;
        let (list, _) = env.repos.jobs.list(&failed()).await.unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0]
            .error
            .as_deref()
            .is_some_and(|e| e.contains("no handler")));
    })
    .await;
}

// Closest test: `a_fatal_error_is_not_retried` (same queue and workers); it cannot be extended because it needs a
// job that never ends, and a quiet spell that is meant to run out.
#[tokio::test]
async fn a_quiet_spell_that_runs_out_names_the_waiting_job() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let registry = Registry::new().on::<Flaky, _, _>(|_, _| std::future::pending());
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        // The job never ends, so the stop gives up after a short grace (`fast()` waits `WAIT_SECS` for a job to finish).
        let short_stop = RunConfig {
            grace: Duration::from_secs(2),
            ..fast()
        };
        let workers = start(&queue, Arc::new(marked(registry)), vec![], &short_stop);
        // Wait for the planted job to be running, then let the quiet spell run out (limit: 2 seconds).
        let ready =
            until_async(|| async { count(&env, "running", Some(Flaky::NAME)).await == 1 }).await;
        let spell = quiet_spell_within(&env, &queue, 2).await;
        workers.stop().await;
        assert!(ready, "the planted job never started");
        let report =
            spell.expect_err("a job that never ends leaves the quiet spell without an end");
        assert!(report.contains("within 2 seconds"), "{report}");
        assert!(
            report.contains("test.flaky running, 0 attempts"),
            "{report}"
        );
        // The marker is listed too; how far it came in 2 seconds depends on the speed of the server.
        assert!(report.contains("test.marker "), "{report}");
    })
    .await;
}

// Closest test: `a_quiet_spell_that_runs_out_names_the_waiting_job` (same report); it cannot be extended because it cannot
// make the list query fail.
#[test]
fn the_jobs_report_names_the_error_when_the_list_cannot_be_read() {
    let report = jobs_summary(Err::<Vec<headla_core::JobInfo>, _>("connection refused"));
    assert_eq!(report, "the jobs could not be listed: connection refused");
}
