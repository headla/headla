//! Services whose reads of the data model and the roles (the snapshot) can be made to fail for a moment, as when the database is away
//! (issue #1251). The cache is off, so every question about a person's roles is one read.

use crate::{Env, PUBLIC_URL, SECRET};
use async_trait::async_trait;
use headla_cache::Cache;
use headla_core::net::hosts::OutboundHosts;
use headla_core::{ApiError, ApiResult, Snapshot};
use headla_db::{Repositories, SnapshotRepository};
use headla_mail::{JobOutbox, Outbox};
use headla_services::auth::breach::{NoSource, RangeSource};
use headla_services::Services;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The real reads, of which a test makes some fail.
pub struct FailingReads {
    real: Arc<dyn SnapshotRepository>,
    /// How many reads still work, and how many fail after them.
    plan: Mutex<(usize, usize)>,
    /// What a read that fails answers.
    why: Mutex<ApiError>,
    /// How long a read that fails takes.
    wait: Mutex<Duration>,
}

impl std::fmt::Debug for FailingReads {
    /// Names the type only: it holds a connection.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FailingReads").finish_non_exhaustive()
    }
}

/// The error of a read that fails, unless a test names another.
fn broken() -> ApiError {
    ApiError::internal("the test made this read fail")
}

impl FailingReads {
    /// From now on `after` reads work, the next `times` fail, and every later one works.
    pub fn fail(&self, after: usize, times: usize) {
        self.fail_with(broken(), after, times);
    }

    /// [`Self::fail`], with `why` as the error of the reads that fail.
    pub fn fail_with(&self, why: ApiError, after: usize, times: usize) {
        self.fail_late(why, Duration::ZERO, (after, times));
    }

    /// [`Self::fail_with`], where each read that fails takes `wait`, as one that waits for a connection in vain.
    pub fn fail_late(&self, why: ApiError, wait: Duration, (after, times): (usize, usize)) {
        *self.why.lock().expect("the error") = why;
        *self.wait.lock().expect("the wait") = wait;
        *self.plan.lock().expect("the plan") = (after, times);
    }

    /// How many of the planned failures have not come yet.
    pub fn left(&self) -> usize {
        self.plan.lock().expect("the plan").1
    }

    /// Whether this read is one that fails.
    fn fails(&self) -> bool {
        let mut plan = self.plan.lock().expect("the plan");
        match *plan {
            (_, 0) => false,
            (0, times) => {
                *plan = (0, times - 1);
                true
            }
            (after, times) => {
                *plan = (after - 1, times);
                false
            }
        }
    }
}

#[async_trait]
impl SnapshotRepository for FailingReads {
    async fn load(&self) -> ApiResult<Snapshot> {
        if self.fails() {
            let wait = *self.wait.lock().expect("the wait");
            tokio::time::sleep(wait).await;
            return Err(self.why.lock().expect("the error").clone());
        }
        self.real.load().await
    }
}

impl Env {
    /// [`Env::offline_services`], and the switch that makes their reads fail.
    pub fn services_with_failing_reads(&self) -> (Services, Arc<FailingReads>) {
        let reads = Arc::new(FailingReads {
            real: self.repos.snapshots.clone(),
            plan: Mutex::default(),
            why: Mutex::new(broken()),
            wait: Mutex::default(),
        });
        let repos = Repositories {
            snapshots: reads.clone(),
            ..self.repos.clone()
        };
        let services = self.offline_services_over(repos, PUBLIC_URL, Arc::new(NoSource));
        (services, reads)
    }

    /// [`Env::offline_services_with`] over `repos`, of which a test may have swapped one.
    pub(crate) fn offline_services_over(
        &self,
        repos: Repositories,
        public_url: &str,
        breach: Arc<dyn RangeSource>,
    ) -> Services {
        let cache = Arc::new(Cache::without_redis("headla:it:offline:"));
        let outbox: Arc<dyn Outbox> =
            Arc::new(JobOutbox::new(repos.outbox.clone(), self.mailer.clone()));
        let secrets = (SECRET.to_vec().into(), outbox, public_url.to_string());
        Services::new_with(repos, cache, secrets, (breach, OutboundHosts::Every))
    }
}
