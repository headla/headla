//! What a worker leaves behind: the jobs it took and did not finish go back to the queue, when Headla stops and before a worker
//! that ended with an error starts again.

use crate::queue::Queue;
use std::time::Duration;
use tokio::sync::watch;

/// The wait before a worker that ended with an error starts again: this long first, twice as long after each failed try, up to the longest.
const FIRST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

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
        Ok(done) if done.rows_affected() > 0 => {
            tracing::info!(
                jobs = done.rows_affected(),
                "jobs this worker had not finished went back to the queue"
            );
            true
        }
        Ok(_) => true,
        Err(e) => {
            tracing::warn!(error = %e, "could not hand back the jobs this worker had not finished");
            false
        }
    }
}

/// Wait and hand back the jobs of `worker`, which ended with an error, until the database takes them; false when told to stop first.
pub(crate) async fn recovered(
    queue: &Queue,
    worker: &str,
    stopped: &mut watch::Receiver<bool>,
) -> bool {
    let mut wait = FIRST_WAIT;
    loop {
        tokio::select! {
            _ = stopped.wait_for(|s| *s) => return false,
            () = tokio::time::sleep(wait) => {}
        }
        if hand_back(queue, worker).await {
            return true;
        }
        wait = (wait * 2).min(LONGEST_WAIT);
    }
}
