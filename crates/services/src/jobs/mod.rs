//! JobService: the Jobs page and its API. Reading needs `select` and the two
//! actions need `update` on `headla:jobs` (superusers have both; nobody else by
//! default). Running the jobs is `headla-jobs`; this only looks at the queue and
//! retries or cancels a job.

use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_core::*;
use headla_db::{JobRepository, Repositories};
use std::sync::Arc;

pub struct JobService {
    ctx: Arc<Context>,
    jobs: Arc<dyn JobRepository>,
}

crate::opaque_debug!(JobService);

impl CrudService for JobService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The 404 of a job that does not exist (in this project's queue).
fn no_such_job() -> ApiError {
    ApiError::not_found("Job not found.")
}

/// The job service, wired to its repository.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> JobService {
    JobService::new(ctx.clone(), repos.jobs.clone())
}

impl JobService {
    pub fn new(ctx: Arc<Context>, jobs: Arc<dyn JobRepository>) -> JobService {
        JobService { ctx, jobs }
    }

    /// One page of jobs, newest first, and how many match in all.
    pub async fn list(&self, filter: JobFilter, acc: &Caller) -> ApiResult<(Vec<JobInfo>, i64)> {
        self.require(acc, "headla:jobs", "select").await?;
        self.jobs.list(&filter.checked()?).await
    }

    pub async fn get(&self, id: &str, acc: &Caller) -> ApiResult<JobInfo> {
        self.require(acc, "headla:jobs", "select").await?;
        self.jobs.get(id).await?.ok_or_else(no_such_job)
    }

    /// The counts of the health panel.
    pub async fn stats(&self, acc: &Caller) -> ApiResult<JobStats> {
        self.require(acc, "headla:jobs", "select").await?;
        self.jobs.stats().await
    }

    /// Queue a failed or cancelled job again.
    pub async fn retry(&self, id: &str, acc: &Caller) -> ApiResult<JobInfo> {
        self.require(acc, "headla:jobs", "update").await?;
        let audit = Audit::new(acc, "retry", "jobs", id);
        match self.jobs.retry(id, audit).await? {
            JobAction::Done => self.written_job(id).await,
            JobAction::Missing => Err(no_such_job()),
            JobAction::WrongState(s) => Err(ApiError::conflict(format!(
                "This job is {s}; only a failed or cancelled job can be retried."
            ))),
        }
    }

    /// Cancel a job that has not started.
    pub async fn cancel(&self, id: &str, acc: &Caller) -> ApiResult<JobInfo> {
        self.require(acc, "headla:jobs", "update").await?;
        let audit = Audit::new(acc, "cancel", "jobs", id);
        match self.jobs.cancel(id, audit).await? {
            JobAction::Done => self.written_job(id).await,
            JobAction::Missing => Err(no_such_job()),
            JobAction::WrongState(s) => Err(ApiError::conflict(format!(
                "This job is {s}; only a queued job can be cancelled."
            ))),
        }
    }

    /// The job after an action on it.
    async fn written_job(&self, id: &str) -> ApiResult<JobInfo> {
        self.jobs.get(id).await?.ok_or_else(no_such_job)
    }
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
