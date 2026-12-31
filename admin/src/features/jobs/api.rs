//! `/jobs`: the background job queue (list, counts, retry, cancel).

use crate::api::enc;
use crate::api::typed::{bare, read, read_counted};
use crate::app::state::AppState;
use headla_wire::jobs::{Job, Stats};

/// One page of jobs and how many match. `state` and `name` may be empty (any).
pub async fn page(
    st: AppState,
    state: &str,
    name: &str,
    limit: usize,
    offset: usize,
) -> Result<(Vec<Job>, usize), String> {
    let mut path = format!("/jobs?limit={limit}&offset={offset}");
    for (key, value) in [("state", state), ("name", name.trim())] {
        if !value.is_empty() {
            path.push_str(&format!("&{key}={}", enc(value)));
        }
    }
    let (jobs, count): (Vec<Job>, _) = read_counted(st, &path).await?;
    let total = usize::try_from(count.matching.unwrap_or(0)).unwrap_or(usize::MAX);
    Ok((jobs, total))
}

/// The counts: queued, running, failed, cancelled, done and failed in 24 hours.
pub async fn stats(st: AppState) -> Result<Stats, String> {
    read(st, "/jobs/stats").await
}

/// Queue a failed or cancelled job again.
pub async fn retry(st: AppState, id: &str) -> Result<(), String> {
    bare(st, "POST", &format!("/jobs/{}/retry", enc(id))).await
}

/// Cancel a job that has not started.
pub async fn cancel(st: AppState, id: &str) -> Result<(), String> {
    bare(st, "POST", &format!("/jobs/{}/cancel", enc(id))).await
}
