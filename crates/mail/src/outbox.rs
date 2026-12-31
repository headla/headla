//! The outbox: where a service puts a message to be sent. Sending is never done in a request.
//! The message is sealed and stored as a row of the transactional outbox, in the same database
//! transaction as the change that causes it (`attach`), so the change and its message exist
//! together or not at all. A relay then moves the row to the queue as a `SendMail` job, and a
//! worker delivers it, with retries.

use crate::{Mailer, OutgoingMail, SendMail};
use async_trait::async_trait;
use headla_core::OutboxStore;
use headla_core::{ApiError, ApiResult, Audit, PendingJob};
use headla_jobs::Job;
use std::sync::Arc;

#[async_trait]
pub trait Outbox: Send + Sync {
    /// Store a message in the outbox with the change `audit` describes: it is queued if and only
    /// if that change commits. Nothing is written until the repository commits `audit`.
    fn attach(&self, audit: &mut Audit, mail: OutgoingMail) -> ApiResult<()>;
    /// Store a message on its own, when no change goes with it. It is sent by a worker, with retries.
    async fn queue(&self, mail: OutgoingMail) -> ApiResult<()>;
    /// Whether messages can be sent now (email is set up, or the log transport is on).
    async fn ready(&self) -> bool;
}

/// The outbox of a running server: the outbox table and the mailer that will deliver.
pub struct JobOutbox {
    store: Arc<dyn OutboxStore>,
    mailer: Arc<Mailer>,
}

impl std::fmt::Debug for JobOutbox {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobOutbox").finish_non_exhaustive()
    }
}

impl JobOutbox {
    pub fn new(store: Arc<dyn OutboxStore>, mailer: Arc<Mailer>) -> JobOutbox {
        JobOutbox { store, mailer }
    }

    /// The outbox row for `mail`: a new message id names the row and the job.
    fn pending(&self, mail: &OutgoingMail) -> ApiResult<PendingJob> {
        let id = headla_core::items::system_id();
        let job = SendMail::seal(mail, self.mailer.jobs_box(), &id)
            .map_err(|e| ApiError::internal(e.to_string()))?;
        let payload = serde_json::to_value(&job).map_err(|e| ApiError::internal(e.to_string()))?;
        Ok(PendingJob {
            id,
            name: SendMail::NAME.into(),
            version: SendMail::VERSION,
            payload,
            max_attempts: SendMail::MAX_ATTEMPTS,
        })
    }
}

#[async_trait]
impl Outbox for JobOutbox {
    fn attach(&self, audit: &mut Audit, mail: OutgoingMail) -> ApiResult<()> {
        audit.queue(self.pending(&mail)?);
        Ok(())
    }

    async fn queue(&self, mail: OutgoingMail) -> ApiResult<()> {
        self.store.add(vec![self.pending(&mail)?]).await
    }

    async fn ready(&self) -> bool {
        self.mailer.ready().await
    }
}

/// An outbox that is not ready while links in email cannot be made safely: with a public address
/// that is `http://` on another machine, a link with a one-time secret would travel unencrypted, so
/// no invite or reset is sent (OWASP Forgot Password Cheat Sheet, "URL Tokens"). The reason is
/// `problem`; the server logs it at start-up.
pub struct LinkGuard {
    inner: Arc<dyn Outbox>,
    problem: Option<String>,
}

impl std::fmt::Debug for LinkGuard {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LinkGuard").finish_non_exhaustive()
    }
}

impl LinkGuard {
    pub fn new(inner: Arc<dyn Outbox>, problem: Option<String>) -> LinkGuard {
        LinkGuard { inner, problem }
    }
}

#[async_trait]
impl Outbox for LinkGuard {
    fn attach(&self, audit: &mut Audit, mail: OutgoingMail) -> ApiResult<()> {
        self.inner.attach(audit, mail)
    }

    async fn queue(&self, mail: OutgoingMail) -> ApiResult<()> {
        self.inner.queue(mail).await
    }

    async fn ready(&self) -> bool {
        self.problem.is_none() && self.inner.ready().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::Audit;

    struct Always;

    #[async_trait]
    impl Outbox for Always {
        fn attach(&self, _audit: &mut Audit, _mail: OutgoingMail) -> ApiResult<()> {
            Ok(())
        }
        async fn queue(&self, _mail: OutgoingMail) -> ApiResult<()> {
            Ok(())
        }
        async fn ready(&self) -> bool {
            true
        }
    }

    #[tokio::test]
    async fn a_problem_with_the_links_makes_the_outbox_not_ready() {
        let fine = LinkGuard::new(Arc::new(Always), None);
        assert!(fine.ready().await);
        let guarded = LinkGuard::new(Arc::new(Always), Some("http on another machine".into()));
        assert!(!guarded.ready().await);
    }
}
