//! How many exports read the database at once (issue #1583; OWASP ASVS 5.0.0 V15.2.2 and V15.4.4). A batch of an export may take long, and
//! it holds one of the few connections meanwhile, so the exports of the whole server take turns: a turn is one batch. Between two batches
//! an export holds none, so a client that reads slowly keeps nobody waiting. The exports of visitors take turns of their own, fewer, because
//! they have connections of their own: no visitor keeps the export of a signed-in person waiting (issue #1861).

use headla_core::{ApiError, ApiResult, Caller, CallerKind};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How many batches are read at once: with `headla_db::POOL_SIZE` connections, five are left for every other request.
const AT_ONCE: usize = 3;

/// The same for the exports of visitors: one of the `headla_db::VISITOR_POOL_SIZE` connections is left for the other visitors.
const VISITORS_AT_ONCE: usize = 1;

/// How long an export waits for its first turn.
const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// The turns, shared by every export of the server. Who waited longest is next.
#[derive(Clone)]
pub(in crate::items) struct Turns {
    visitors: Arc<Semaphore>,
    others: Arc<Semaphore>,
}

impl Turns {
    pub(in crate::items) fn new() -> Turns {
        let turns = |at_once| Arc::new(Semaphore::new(at_once));
        Turns {
            visitors: turns(VISITORS_AT_ONCE),
            others: turns(AT_ONCE),
        }
    }

    /// The turn for the first batch of an export of `caller`. Who waits longer than [`LONGEST_WAIT`] is told that the server is busy: the answer has not begun.
    pub(super) async fn first(&self, caller: &Caller) -> ApiResult<OwnedSemaphorePermit> {
        let turn = tokio::time::timeout(LONGEST_WAIT, self.next(caller)).await;
        turn.unwrap_or_else(|_| {
            tracing::warn!("an export was not started: every turn stayed taken");
            Err(ApiError::Busy(LONGEST_WAIT.as_secs()))
        })
    }

    /// The turn for a later batch, however long it takes: the answer is on its way and could only be broken off.
    pub(super) async fn next(&self, caller: &Caller) -> ApiResult<OwnedSemaphorePermit> {
        let turns = match caller.kind() {
            CallerKind::Anonymous => &self.visitors,
            _ => &self.others,
        };
        let turn = turns.clone().acquire_owned().await;
        turn.map_err(|e| ApiError::internal(e.to_string()))
    }
}

#[cfg(test)]
#[path = "turns_tests.rs"]
mod tests;
