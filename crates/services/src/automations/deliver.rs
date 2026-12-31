//! Making a delivery: opening the key, sending through the `webhook` action, and keeping the record of the attempt. Used by the
//! delivery job and by "Send test", so both are recorded the same way and both sign the same way.

use super::actions::{self, Call};
use super::jobs::{DeliverWebhook, DispatchWebhooks};
use crate::shared::clock::{iso_of, now_secs};
use headla_core::automations::{delivery_body, webhook_event, Delivery, Happened};
use headla_core::net::hosts::OutboundHosts;
use headla_core::{ApiError, ApiResult, Registry};
use headla_db::{StoredWebhook, WebhookRepository};
use headla_jobs::{JobContext, JobError, Queue, Registry as Jobs};
use headla_net::Client;
use headla_secrets::SecretBox;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the delivery jobs and "Send test" use to send.
pub struct Deliverer {
    hooks: Arc<dyn WebhookRepository>,
    sealed: SecretBox,
    client: Client,
    actions: Registry<dyn actions::Action>,
}

crate::opaque_debug!(Deliverer);

impl Deliverer {
    /// A deliverer that calls `hosts` and no other.
    pub fn new(
        hooks: Arc<dyn WebhookRepository>,
        sealed: SecretBox,
        hosts: OutboundHosts,
    ) -> Deliverer {
        Deliverer {
            hooks,
            sealed,
            client: Client::new(hosts),
            actions: actions::builtin(),
        }
    }

    /// Make one attempt (`runs` is which attempt this is and how many there are) and keep its record: `id` is the id of the delivery and the time it happened. An attempt that fails is a record with `retry` (more attempts
    /// follow) or `failed` (the last one), never an error: the caller decides whether to run it again.
    pub async fn attempt(
        &self,
        hook: &StoredWebhook,
        what: &Happened,
        id: (&str, &str),
        runs: (u32, u32),
    ) -> ApiResult<Delivery> {
        let (delivery, time) = id;
        let started = Instant::now();
        let now = now_secs();
        let outcome = match (
            self.sealed.open(&hook.secret_enc),
            self.actions.get("webhook"),
        ) {
            (Ok(secret), Some(action)) => {
                let body = delivery_body(what, delivery, time);
                let call = Call {
                    url: &hook.webhook.url,
                    body: &body,
                    secret: &secret,
                    delivery,
                    event: &what.event,
                    time: now,
                };
                action.run(&self.client, &call).await
            }
            (Err(e), _) => {
                tracing::error!(webhook = %hook.webhook.id, error = %e, "the signing key of a webhook could not be opened");
                actions::Outcome {
                    http_status: None,
                    error: Some("the signing key can't be opened".into()),
                }
            }
            (_, None) => actions::Outcome {
                http_status: None,
                error: Some("there is no action to send with".into()),
            },
        };
        let status = match (&outcome.error, runs.0 < runs.1) {
            (None, _) => "ok",
            (Some(_), true) => "retry",
            (Some(_), false) => "failed",
        };
        let record = Delivery {
            id: headla_core::items::system_id(),
            webhook: hook.webhook.id.clone(),
            delivery: delivery.to_string(),
            event: what.event.clone(),
            collection: what.collection.clone(),
            item: what.item.map(|i| i.to_string()),
            attempt: runs.0,
            status: status.into(),
            http_status: outcome.http_status,
            error: outcome.error,
            at: iso_of(now),
            duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        };
        self.hooks.record(&record).await?;
        Ok(record)
    }

    /// The delivery job: one attempt for one webhook. A webhook that is gone or switched off since the job was queued gets nothing.
    async fn deliver(&self, job: DeliverWebhook, ctx: JobContext) -> Result<(), JobError> {
        let hook = self
            .hooks
            .stored(&job.webhook)
            .await
            .map_err(JobError::retry)?;
        let Some(hook) = hook.filter(|h| h.webhook.enabled) else {
            return Ok(());
        };
        let runs = (ctx.attempt.max(1), ctx.max_attempts.max(1));
        let record = self
            .attempt(&hook, &job.what, (&job.uid, &job.time), runs)
            .await
            .map_err(JobError::retry)?;
        match record.error {
            None => Ok(()),
            Some(why) => Err(JobError::retry(why)),
        }
    }

    /// The dispatch job: queue one delivery for each switched-on webhook that listens, once each.
    async fn dispatch(&self, job: DispatchWebhooks, queue: &Queue) -> Result<(), JobError> {
        let (Some(event), Some(collection)) =
            (webhook_event(&job.what.event), &job.what.collection)
        else {
            return Ok(());
        };
        for webhook in self
            .hooks
            .listening(event, collection)
            .await
            .map_err(JobError::retry)?
        {
            let key = format!("webhook:{}:{webhook}", job.uid);
            let delivery = DeliverWebhook {
                webhook,
                uid: headla_core::items::system_id(),
                what: job.what.clone(),
                time: job.time.clone(),
            };
            queue
                .enqueue_once(&delivery, &key, Duration::ZERO)
                .await
                .map_err(JobError::retry)?;
        }
        Ok(())
    }

    /// Add the handlers of `webhooks.dispatch` and `webhooks.deliver` to `registry`.
    pub fn register(self: &Arc<Self>, registry: Jobs, queue: Queue) -> Jobs {
        let (for_dispatch, for_deliver) = (self.clone(), self.clone());
        registry
            .on::<DispatchWebhooks, _, _>(move |job, _| {
                let (me, queue) = (for_dispatch.clone(), queue.clone());
                async move { me.dispatch(job, &queue).await }
            })
            .on::<DeliverWebhook, _, _>(move |job, ctx| {
                let me = for_deliver.clone();
                async move { me.deliver(job, ctx).await }
            })
    }
}

/// The error of a webhook that does not exist.
pub(crate) fn no_such_webhook() -> ApiError {
    ApiError::not_found("Webhook not found.")
}
