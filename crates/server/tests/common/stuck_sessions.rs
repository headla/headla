//! A session repository over the real one whose renewal of the caller's own session after a change can be made to find no
//! row (#748): every other call goes to the real repository, so signing in and renewing work as always.

use async_trait::async_trait;
use headla_core::net::hosts::OutboundHosts;
use headla_core::*;
use headla_db::{
    Attempt, Checked, Holder, NewSession, Race, Renew, Renewed, Rotated, SessionRepository, Spent,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The real repository, with a switch that makes `rotate` answer "no such session".
pub struct StuckSessions {
    pub real: Arc<dyn SessionRepository>,
    pub stuck: AtomicBool,
}

impl StuckSessions {
    pub fn over(real: Arc<dyn SessionRepository>) -> Arc<StuckSessions> {
        Arc::new(StuckSessions {
            real,
            stuck: AtomicBool::new(false),
        })
    }

    /// From now on a rotation finds no row.
    pub fn stick(&self) {
        self.stuck.store(true, Ordering::SeqCst);
    }
}

#[async_trait]
impl SessionRepository for StuckSessions {
    async fn insert(&self, s: NewSession<'_>) -> ApiResult<f64> {
        self.real.insert(s).await
    }
    async fn renew(&self, r: Renew<'_>) -> ApiResult<Attempt<Renewed>> {
        self.real.renew(r).await
    }
    async fn holder(&self, token_hash: &str) -> ApiResult<Option<Holder>> {
        self.real.holder(token_hash).await
    }
    async fn take_replaced(&self, r: Race<'_>) -> ApiResult<Attempt<()>> {
        self.real.take_replaced(r).await
    }
    async fn spent(&self, token_hash: &str, idle_secs: f64) -> ApiResult<Option<Spent>> {
        self.real.spent(token_hash, idle_secs).await
    }
    async fn delete(&self, token_hash: &str) -> ApiResult<bool> {
        self.real.delete(token_hash).await
    }
    async fn delete_for_user(&self, user_id: &str, checked: &Checked) -> ApiResult<u64> {
        self.real.delete_for_user(user_id, checked).await
    }
    async fn delete_others(&self, user_id: &str, keep: &str) -> ApiResult<u64> {
        self.real.delete_others(user_id, keep).await
    }
    async fn delete_one(&self, user_id: &str, id: &str, checked: &Checked) -> ApiResult<bool> {
        self.real.delete_one(user_id, id, checked).await
    }
    async fn list(&self, user_id: &str) -> ApiResult<Vec<Session>> {
        self.real.list(user_id).await
    }
    async fn touch(&self, id: &str, idle_secs: f64) -> ApiResult<bool> {
        self.real.touch(id, idle_secs).await
    }
    async fn rotate(
        &self,
        id: &str,
        new_hash: &str,
        ttl_secs: f64,
        version: Option<i64>,
    ) -> ApiResult<Option<Rotated>> {
        if self.stuck.load(Ordering::SeqCst) {
            return Ok(None);
        }
        self.real.rotate(id, new_hash, ttl_secs, version).await
    }
}

/// The services of `env` (as `offline_services_at`), over `repos` in place of the environment's own: a test swaps one
/// repository for a test double and keeps the rest.
pub fn services_over(
    env: &headla_testkit::Env,
    repos: headla_db::Repositories,
    public_url: &str,
) -> headla_services::Services {
    use headla_mail::{JobOutbox, Outbox};
    let cache = Arc::new(headla_cache::Cache::without_redis("headla:it:over:"));
    let outbox: Arc<dyn Outbox> =
        Arc::new(JobOutbox::new(repos.outbox.clone(), env.mailer.clone()));
    let secrets = (
        headla_testkit::SECRET.to_vec().into(),
        outbox,
        public_url.to_string(),
    );
    let breach = Arc::new(headla_services::auth::breach::NoSource);
    headla_services::Services::new_with(repos, cache, secrets, (breach, OutboundHosts::Every))
}
