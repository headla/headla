//! Fake API token and setup repositories.

use super::{locked, push, Log};
use async_trait::async_trait;
use headla_core::*;
use headla_db::{ApiTokenRepository, JobRepository, SetupRepository};
use std::sync::Mutex;

/// Tokens with the digest of their secret; `touched` lists the uses recorded.
pub struct FakeApiTokens {
    pub tokens: Mutex<Vec<StoredToken>>,
    pub touched: Mutex<Vec<String>>,
    log: Log,
}

impl FakeApiTokens {
    pub fn new(log: Log) -> Self {
        FakeApiTokens {
            tokens: Mutex::default(),
            touched: Mutex::default(),
            log,
        }
    }

    /// Change what the fake says about a token's status (`expired`, ...).
    pub fn set_status(&self, id: &str, status: &str) {
        if let Ok(mut all) = self.tokens.lock() {
            for t in all.iter_mut().filter(|t| t.token.id == id) {
                t.token.status = status.into();
            }
        }
    }
}

#[async_trait]
impl ApiTokenRepository for FakeApiTokens {
    async fn list(&self) -> ApiResult<Vec<ApiToken>> {
        let mut all: Vec<ApiToken> = locked(&self.tokens)?
            .iter()
            .map(|t| t.token.clone())
            .collect();
        all.reverse();
        Ok(all)
    }
    async fn insert(
        &self,
        token: &ApiToken,
        hash: &str,
        created_by: Option<&str>,
        audit: Audit,
    ) -> ApiResult<()> {
        locked(&self.tokens)?.push(StoredToken {
            token: token.clone(),
            hash: hash.into(),
            person: created_by.map(String::from),
        });
        push(&self.log, audit);
        Ok(())
    }
    async fn by_hash(&self, hash: &str) -> ApiResult<Option<StoredToken>> {
        Ok(locked(&self.tokens)?
            .iter()
            .find(|t| t.hash == hash)
            .cloned())
    }
    async fn get(&self, id: &str) -> ApiResult<Option<ApiToken>> {
        Ok(locked(&self.tokens)?
            .iter()
            .find(|t| t.token.id == id)
            .map(|t| t.token.clone()))
    }
    async fn revoke(&self, id: &str, audit: Audit) -> ApiResult<bool> {
        let mut all = locked(&self.tokens)?;
        let Some(t) = all
            .iter_mut()
            .find(|t| t.token.id == id && t.token.status != "revoked")
        else {
            return Ok(false);
        };
        t.token.status = "revoked".into();
        push(&self.log, audit);
        Ok(true)
    }
    async fn touch(&self, id: &str) -> ApiResult<()> {
        locked(&self.touched)?.push(id.into());
        Ok(())
    }
}

/// Setup state: open until the first superuser is created.
pub struct FakeSetup {
    pub done: Mutex<bool>,
    /// (project name, first superuser) of each completed setup.
    pub created: Mutex<Vec<(String, User)>>,
    /// The breach-check switch the last completed setup stored (none before one completed).
    pub breach: Mutex<Option<bool>>,
    log: Log,
}

impl FakeSetup {
    pub fn new(log: Log) -> Self {
        FakeSetup {
            done: Mutex::new(false),
            created: Mutex::default(),
            breach: Mutex::default(),
            log,
        }
    }
}

#[async_trait]
impl SetupRepository for FakeSetup {
    async fn needs_setup(&self) -> ApiResult<bool> {
        Ok(!*locked(&self.done)?)
    }
    async fn complete(
        &self,
        project_name: &str,
        user: &User,
        _admin: &Role,
        check_breached: bool,
        audit: Audit,
    ) -> ApiResult<bool> {
        let mut done = locked(&self.done)?;
        if *done {
            return Ok(false);
        }
        *done = true;
        *locked(&self.breach)? = Some(check_breached);
        locked(&self.created)?.push((project_name.into(), user.clone()));
        push(&self.log, audit);
        Ok(true)
    }
    async fn administrator(&self, _admin: &Role, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
}

/// Jobs by state, with the same retry and cancel rules as the database.
pub struct FakeJobs {
    pub jobs: Mutex<Vec<JobInfo>>,
    log: Log,
}

impl FakeJobs {
    pub fn new(log: Log) -> Self {
        FakeJobs {
            jobs: Mutex::default(),
            log,
        }
    }

    /// A job in `state` with this id.
    pub fn add(&self, id: &str, name: &str, state: &str) {
        let job = JobInfo {
            id: id.into(),
            name: name.into(),
            version: 1,
            state: state.into(),
            attempts: 3,
            max_attempts: 3,
            run_at: "2026-11-25T10:00:00Z".into(),
            done_at: None,
            error: (state == "failed").then(|| "it broke".to_string()),
            payload: serde_json::json!({"n": 1}),
        };
        if let Ok(mut all) = self.jobs.lock() {
            all.push(job);
        }
    }

    fn act(&self, id: &str, from: &[&str], to: &str, audit: Audit) -> ApiResult<JobAction> {
        let mut all = locked(&self.jobs)?;
        let Some(job) = all.iter_mut().find(|j| j.id == id) else {
            return Ok(JobAction::Missing);
        };
        if !from.contains(&job.state.as_str()) {
            return Ok(JobAction::WrongState(job.state.clone()));
        }
        job.state = to.into();
        push(&self.log, audit);
        Ok(JobAction::Done)
    }
}

#[async_trait]
impl JobRepository for FakeJobs {
    async fn list(&self, f: &JobFilter) -> ApiResult<(Vec<JobInfo>, i64)> {
        let all: Vec<JobInfo> = locked(&self.jobs)?
            .iter()
            .filter(|j| f.state.as_ref().is_none_or(|s| *s == j.state))
            .filter(|j| f.name.as_ref().is_none_or(|n| *n == j.name))
            .cloned()
            .collect();
        let total = all.len() as i64;
        let page = all
            .into_iter()
            .skip(f.offset as usize)
            .take(f.limit as usize);
        Ok((page.collect(), total))
    }
    async fn get(&self, id: &str) -> ApiResult<Option<JobInfo>> {
        Ok(locked(&self.jobs)?.iter().find(|j| j.id == id).cloned())
    }
    async fn stats(&self) -> ApiResult<JobStats> {
        let all = locked(&self.jobs)?;
        let n = |s: &str| all.iter().filter(|j| j.state == s).count() as i64;
        Ok(JobStats {
            queued: n("queued"),
            running: n("running"),
            failed: n("failed"),
            cancelled: n("cancelled"),
            done_24h: n("done"),
            failed_24h: n("failed"),
        })
    }
    async fn retry(&self, id: &str, audit: Audit) -> ApiResult<JobAction> {
        self.act(id, &["failed", "cancelled"], "queued", audit)
    }
    async fn cancel(&self, id: &str, audit: Audit) -> ApiResult<JobAction> {
        self.act(id, &["queued"], "cancelled", audit)
    }
    async fn clean_up(&self, _days: u32) -> ApiResult<u64> {
        Ok(0)
    }
}
