//! The rebuilds of the policies of one process share their work (issue #1680; OWASP ASVS 5.0.0 V15.4.4). Each change of the permissions asks
//! for one, and one that waits for a table in use holds a connection however long that takes. So one runs at a time, the others wait without a
//! connection, and the next one, which reads what all of them have saved, answers for all of them.

use headla_core::ApiResult;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;

/// The rebuilds of one project; every clone shares them.
#[derive(Clone, Debug, Default)]
pub struct Rebuilds(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    /// How many rebuilds were asked for.
    asked: AtomicU64,
    /// The last one that succeeded. Whoever holds it is the one that runs.
    last: Mutex<Last>,
}

#[derive(Debug, Default)]
struct Last {
    /// It began after this many were asked for, so it answers for each of them.
    covers: u64,
    /// The row policies it skipped.
    skipped: Vec<String>,
}

impl Rebuilds {
    /// What a rebuild that began after this call answered: `rebuild`, when no other one did. A failure is only the answer of the one that
    /// ran; the next one that waits tries again.
    pub(crate) async fn share<F>(&self, rebuild: impl FnOnce() -> F) -> ApiResult<Vec<String>>
    where
        F: Future<Output = ApiResult<Vec<String>>>,
    {
        let number = self.0.asked.fetch_add(1, Ordering::SeqCst) + 1;
        let mut last = self.0.last.lock().await;
        if last.covers >= number {
            return Ok(last.skipped.clone());
        }
        let covers = self.0.asked.load(Ordering::SeqCst);
        let skipped = rebuild().await?;
        *last = Last {
            covers,
            skipped: skipped.clone(),
        };
        Ok(skipped)
    }
}

#[cfg(test)]
#[path = "rebuilds_tests.rs"]
mod tests;
