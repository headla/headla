//! What a worker leaves behind: the jobs it took and did not finish go back to the queue, when Headla stops and before a worker
//! that ended with an error starts again.

use crate::queue::Queue;
use std::time::Duration;
use tokio::sync::watch;

/// The shortest and the longest wait before a worker that ended with an error starts again.
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// The wait after `last`, when the worker then ran for `ran`: twice as long within the limits, so a fault that stays does not fill the
/// log. A worker that ran for the longest wait or more had recovered, and the waits begin again.
pub(crate) fn next_wait(last: Duration, ran: Duration) -> Duration {
    if ran >= LONGEST_WAIT {
        return FIRST_WAIT;
    }
    (last * 2).clamp(FIRST_WAIT, LONGEST_WAIT)
}

/// Put back the jobs this worker took and did not finish. A worker fetches jobs ahead of running them (`Queued`), and a job whose
/// handler was dropped at the end of the grace period is still `Running`: both rows stay locked by a worker that is gone, and no
/// other worker takes them until the queue library's orphan window (minutes) ends. The ones that finished are `Done` and are left.
///
/// The worker may have dropped a fetch of its own at the moment it closed: the statement is on its way to the database and can
/// commit after this runs. Every connection of the pool that is idle is taken first (taking one waits until the database has
/// answered whatever was left unread on it), so the update comes after that commit. False when the database could not be asked.
pub(crate) async fn hand_back(queue: &Queue, worker: &str) -> bool {
    let pool = queue.pool();
    let mut held = vec![];
    for _ in 0..pool.size() {
        match tokio::time::timeout(Duration::from_millis(250), pool.acquire()).await {
            Ok(Ok(conn)) => held.push(conn),
            _ => break,
        }
    }
    let update = sqlx::query(
        "UPDATE apalis.jobs SET status = 'Pending', lock_by = NULL, lock_at = NULL
         WHERE job_type = $1 AND lock_by = $2 AND status IN ('Queued', 'Running')",
    )
    .bind(queue.name())
    .bind(worker);
    let handed = match held.last_mut() {
        Some(conn) => update.execute(&mut **conn).await,
        None => update.execute(pool).await,
    };
    match handed {
        Ok(done) => {
            let jobs = done.rows_affected();
            tracing::info!(
                jobs,
                "handed the unfinished jobs of this worker back to the queue"
            );
            true
        }
        Err(e) => {
            tracing::warn!(error = %e, "could not hand back the jobs this worker had not finished");
            false
        }
    }
}

/// Wait and hand back the jobs of `worker`, which ended with an error, until the database takes them; `wait` grows with each try.
/// False when told to stop first.
pub(crate) async fn recovered(
    queue: &Queue,
    worker: &str,
    wait: &mut Duration,
    stopped: &mut watch::Receiver<bool>,
) -> bool {
    loop {
        tokio::select! {
            _ = stopped.wait_for(|s| *s) => return false,
            () = tokio::time::sleep(*wait) => {}
        }
        if hand_back(queue, worker).await {
            return true;
        }
        *wait = next_wait(*wait, Duration::ZERO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_up_to_the_longest_and_begins_again_after_a_long_run() {
        let secs = Duration::from_secs;
        let waits = std::iter::successors(Some(secs(1)), |last| Some(next_wait(*last, secs(29))));
        let seen: Vec<u64> = waits.take(7).map(|w| w.as_secs()).collect();
        assert_eq!(seen, [1, 2, 4, 8, 16, 30, 30]);
        assert_eq!(
            next_wait(Duration::ZERO, Duration::ZERO),
            secs(1),
            "the first wait"
        );
        assert_eq!(next_wait(secs(16), secs(30)), secs(1), "after a long run");
    }
}
