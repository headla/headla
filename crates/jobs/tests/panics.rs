//! A job handler that panics is a failed job, not a dead worker (OWASP ASVS 5.0.0 V16.5.3 and
//! V16.5.4, the "last resort" error handler): the panic's message is kept as the job's error, the
//! job is retried by the same policy as any failure, the worker keeps running and the next job
//! still runs.

mod common;

use common::{fast, queue, rows, until, until_async, Flaky};
use headla_core::{JobFilter, JobInfo};
use headla_jobs::{start, Job, JobError, Registry};
use headla_testkit::with_env;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// A job whose handler panics on its first runs.
#[derive(Serialize, Deserialize)]
struct Explodes {
    panic_times: u32,
}

impl Job for Explodes {
    const NAME: &'static str = "test.explodes";
    const MAX_ATTEMPTS: u32 = 3;
}

/// The jobs in this state, by name.
async fn in_state(env: &headla_testkit::Env, state: &str) -> Vec<JobInfo> {
    let filter = JobFilter {
        state: Some(state.into()),
        limit: 50,
        ..Default::default()
    };
    env.repos.jobs.list(&filter).await.unwrap().0
}

#[tokio::test]
async fn a_panicking_handler_is_a_failed_job_with_its_message_and_the_worker_goes_on() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let panics = Arc::new(AtomicU32::new(0));
        let flaky_runs = Arc::new(AtomicU32::new(0));
        let (count, ran) = (panics.clone(), flaky_runs.clone());
        let registry = Arc::new(
            Registry::new()
                .on::<Explodes, _, _>(move |job, _| {
                    let n = count.fetch_add(1, Ordering::SeqCst) + 1;
                    async move {
                        if n <= job.panic_times {
                            panic!("the handler broke on run {n}");
                        }
                        Ok::<(), JobError>(())
                    }
                })
                .on::<Flaky, _, _>(move |_, _| {
                    ran.fetch_add(1, Ordering::SeqCst);
                    async { Ok(()) }
                }),
        );
        // Panics on every one of its three runs, so it ends in the failed list.
        queue.enqueue(&Explodes { panic_times: 9 }).await.unwrap();
        let workers = start(&queue, registry, vec![], &fast());
        until(|| panics.load(Ordering::SeqCst) >= 3).await;
        // The worker is still alive: a job queued after the panics runs.
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        until(|| flaky_runs.load(Ordering::SeqCst) >= 1).await;
        until_async(|| async { !in_state(&env, "failed").await.is_empty() }).await;
        workers.stop().await;
        assert_eq!(
            panics.load(Ordering::SeqCst),
            3,
            "retried up to the maximum"
        );
        assert_eq!(flaky_runs.load(Ordering::SeqCst), 1, "the next job ran");
        let failed = in_state(&env, "failed").await;
        assert_eq!(failed.len(), 1, "{failed:?}");
        let job = &failed[0];
        assert_eq!((job.name.as_str(), job.attempts), ("test.explodes", 3));
        assert_eq!(
            job.error.as_deref(),
            Some("test.explodes panicked: the handler broke on run 3")
        );
        let states: Vec<String> = rows(&env, &queue).await.into_iter().map(|r| r.0).collect();
        assert_eq!(states, ["Failed", "Done"], "nothing was lost");
    })
    .await;
}

/// `panic = "abort"` would turn every panic in a handler into the end of the process, and no
/// guard could catch it: the workspace never sets it, in any profile.
#[test]
fn no_profile_aborts_on_panic() {
    let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in ["Cargo.toml", ".cargo/config.toml"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            !compact.contains("panic=\"abort\""),
            "{file} sets panic = \"abort\""
        );
        assert!(
            !compact.contains("-Cpanic=abort"),
            "{file} passes -C panic=abort"
        );
    }
}
