//! WebhookService: the Webhooks page and its API. Every call needs a grant on `headla:webhooks` (superusers hold them all, nobody else
//! by default): `select` to read, `insert` to make, `update` to change, renew the key or send a test, `delete` to delete. The key
//! that signs the deliveries is made here, sealed with the keyring and shown to the person once.

use super::deliver::{no_such_webhook, Deliverer};
use crate::shared::clock::iso_now;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_core::automations::*;
use headla_core::items::told;
use headla_core::{random_token, ApiError, ApiResult, Audit, Caller};
use headla_db::{Repositories, WebhookRepository};
use headla_secrets::SecretBox;
use serde_json::json;
use std::sync::Arc;

/// The purpose the signing keys are sealed under (a key of its own, derived from the server secret).
pub const SECRET_PURPOSE: &str = "webhook-secret";

/// Every signing key starts with this, so a leaked one is easy to recognise.
pub const SECRET_PREFIX: &str = "whsec_";

/// A webhook that was just made (or whose key was renewed) with its key: the only time the key exists in clear.
pub struct WithSecret {
    pub webhook: Webhook,
    pub secret: String,
}

impl std::fmt::Debug for WithSecret {
    /// The key is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WithSecret")
            .field("webhook", &self.webhook)
            .field("secret", &"[redacted]")
            .finish()
    }
}

pub struct WebhookService {
    ctx: Arc<Context>,
    hooks: Arc<dyn WebhookRepository>,
    sealed: SecretBox,
    deliverer: Arc<Deliverer>,
}

crate::opaque_debug!(WebhookService);

impl CrudService for WebhookService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The webhook service, wired to its repository and the key it seals with.
pub(crate) fn build(
    ctx: &Arc<Context>,
    repos: &Repositories,
    keys: &headla_secrets::Keyring,
) -> WebhookService {
    let sealed = SecretBox::with_keys(keys, SECRET_PURPOSE);
    let (hooks, hosts) = (repos.webhooks.clone(), ctx.hosts.clone());
    let deliverer = Arc::new(Deliverer::new(hooks, sealed.clone(), hosts));
    WebhookService {
        ctx: ctx.clone(),
        hooks: repos.webhooks.clone(),
        sealed,
        deliverer,
    }
}

/// What the activity entry says about a webhook: never the key.
fn summary(w: &Webhook) -> serde_json::Value {
    json!({"name": w.name, "url": w.url, "collections": w.collections, "events": w.events, "enabled": w.enabled})
}

impl WebhookService {
    /// What sends the deliveries: the jobs of the server use it.
    pub fn deliverer(&self) -> Arc<Deliverer> {
        self.deliverer.clone()
    }

    pub async fn list(&self, acc: &Caller) -> ApiResult<Vec<Webhook>> {
        self.require(acc, "headla:webhooks", "select").await?;
        self.hooks.list().await
    }

    pub async fn get(&self, id: &str, acc: &Caller) -> ApiResult<Webhook> {
        self.require(acc, "headla:webhooks", "select").await?;
        self.hooks.get(id).await?.ok_or_else(no_such_webhook)
    }

    /// The newest attempts to deliver to a webhook.
    pub async fn deliveries(&self, id: &str, acc: &Caller) -> ApiResult<Vec<Delivery>> {
        self.require(acc, "headla:webhooks", "select").await?;
        self.get(id, acc).await?;
        self.hooks.deliveries(id, KEEP_DELIVERIES).await
    }

    /// Every collection a person lists exists.
    async fn known_collections(&self, list: &[String]) -> ApiResult<()> {
        let a = self.access().await?;
        match list.iter().find(|c| a.collection(c).is_none()) {
            Some(c) => Err(ApiError::field(
                "collections",
                format!("\"{c}\" is not a collection.", c = told(c)),
            )),
            None => Ok(()),
        }
    }

    /// The operator has allowed the host of `url`.
    fn known_host(&self, url: &str) -> ApiResult<()> {
        let hosts = &self.ctx.hosts;
        hosts
            .check_url(url)
            .map_err(|no| ApiError::field("url", no.to_string()))
    }

    /// Make a webhook. The answer carries its key, shown only this once.
    pub async fn create(&self, given: &WebhookPatch, acc: &Caller) -> ApiResult<WithSecret> {
        self.require(acc, "headla:webhooks", "insert").await?;
        let g = check_webhook_patch(given, true)?;
        let collections = g.collections.unwrap_or_default();
        self.known_collections(&collections).await?;
        let url = g.url.unwrap_or_default();
        self.known_host(&url)?;
        let secret = format!("{SECRET_PREFIX}{}", random_token());
        let sealed = self
            .sealed
            .seal(&secret)
            .map_err(|e| ApiError::internal(e.to_string()))?;
        let hook = Webhook {
            id: headla_core::Key::random().to_string(),
            name: g.name.unwrap_or_default(),
            url,
            collections,
            events: g.events.unwrap_or_default(),
            enabled: g.enabled.unwrap_or(true),
            created: String::new(),
            updated: String::new(),
        };
        let mut audit = Audit::new(acc, "create", "webhooks", &hook.id);
        audit.after = Some(summary(&hook));
        self.hooks
            .insert(&hook, &sealed, acc.user.as_deref(), audit)
            .await?;
        let webhook = self.hooks.get(&hook.id).await?.unwrap_or(hook);
        Ok(WithSecret { webhook, secret })
    }

    /// Change a webhook (only the fields that are given).
    pub async fn update(&self, id: &str, given: &WebhookPatch, acc: &Caller) -> ApiResult<Webhook> {
        self.require(acc, "headla:webhooks", "update").await?;
        let patch = check_webhook_patch(given, false)?;
        if let Some(c) = &patch.collections {
            self.known_collections(c).await?;
        }
        let before = self.hooks.get(id).await?.ok_or_else(no_such_webhook)?;
        let mut audit = Audit::new(acc, "update", "webhooks", id);
        audit.before = Some(summary(&before));
        let mut after = before.clone();
        after.name = patch.name.clone().unwrap_or(after.name);
        after.url = patch.url.clone().unwrap_or(after.url);
        after.collections = patch.collections.clone().unwrap_or(after.collections);
        after.events = patch.events.clone().unwrap_or(after.events);
        after.enabled = patch.enabled.unwrap_or(after.enabled);
        // A webhook whose host was taken from the list can still be switched off, and stay so.
        if after.enabled || after.url != before.url {
            self.known_host(&after.url)?;
        }
        audit.after = Some(summary(&after));
        if !self.hooks.update(id, &patch, audit).await? {
            return Err(no_such_webhook());
        }
        self.hooks.get(id).await?.ok_or_else(no_such_webhook)
    }

    /// Make a new key for a webhook (the old one stops working at once); shown only this once.
    pub async fn renew_secret(&self, id: &str, acc: &Caller) -> ApiResult<WithSecret> {
        self.require(acc, "headla:webhooks", "update").await?;
        let webhook = self.hooks.get(id).await?.ok_or_else(no_such_webhook)?;
        let secret = format!("{SECRET_PREFIX}{}", random_token());
        let sealed = self
            .sealed
            .seal(&secret)
            .map_err(|e| ApiError::internal(e.to_string()))?;
        let mut audit = Audit::new(acc, "update", "webhooks", id);
        audit.after = Some(json!({"secret": "renewed"}));
        if !self.hooks.set_secret(id, &sealed, audit).await? {
            return Err(no_such_webhook());
        }
        Ok(WithSecret { webhook, secret })
    }

    pub async fn delete(&self, id: &str, acc: &Caller) -> ApiResult<()> {
        self.require(acc, "headla:webhooks", "delete").await?;
        let before = self.hooks.get(id).await?.ok_or_else(no_such_webhook)?;
        let mut audit = Audit::new(acc, "delete", "webhooks", id);
        audit.before = Some(summary(&before));
        if self.hooks.delete(id, audit).await? {
            Ok(())
        } else {
            Err(no_such_webhook())
        }
    }

    /// Send a test delivery now (not through the queue, and with no retry), so a person sees at once whether the receiver answers. It
    /// is kept in the deliveries like any other.
    pub async fn send_test(&self, id: &str, acc: &Caller) -> ApiResult<Delivery> {
        self.require(acc, "headla:webhooks", "update").await?;
        let hook = self.hooks.stored(id).await?.ok_or_else(no_such_webhook)?;
        let what = Happened {
            event: TEST_EVENT.into(),
            collection: None,
            item: None,
        };
        let delivery = headla_core::items::system_id();
        self.deliverer
            .attempt(&hook, &what, (&delivery, &iso_now()), (1, 1))
            .await
    }
}
