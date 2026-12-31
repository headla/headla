//! A fake of the webhook repository: webhooks with their sealed keys, and the attempts recorded.

use super::{locked, push, Log};
use async_trait::async_trait;
use headla_core::*;
use headla_db::{StoredWebhook, WebhookRepository};
use std::sync::Mutex;

pub struct FakeWebhooks {
    pub hooks: Mutex<Vec<StoredWebhook>>,
    pub attempts: Mutex<Vec<Delivery>>,
    log: Log,
}

impl FakeWebhooks {
    pub fn new(log: Log) -> Self {
        FakeWebhooks {
            hooks: Mutex::default(),
            attempts: Mutex::default(),
            log,
        }
    }
}

#[async_trait]
impl WebhookRepository for FakeWebhooks {
    async fn list(&self) -> ApiResult<Vec<Webhook>> {
        let mut all: Vec<Webhook> = locked(&self.hooks)?
            .iter()
            .map(|h| h.webhook.clone())
            .collect();
        all.reverse();
        Ok(all)
    }
    async fn get(&self, id: &str) -> ApiResult<Option<Webhook>> {
        Ok(locked(&self.hooks)?
            .iter()
            .find(|h| h.webhook.id == id)
            .map(|h| h.webhook.clone()))
    }
    async fn stored(&self, id: &str) -> ApiResult<Option<StoredWebhook>> {
        Ok(locked(&self.hooks)?
            .iter()
            .find(|h| h.webhook.id == id)
            .cloned())
    }
    async fn listening(&self, event: &str, collection: &str) -> ApiResult<Vec<String>> {
        Ok(locked(&self.hooks)?
            .iter()
            .map(|h| &h.webhook)
            .filter(|w| w.enabled && w.events.iter().any(|e| e == event))
            .filter(|w| w.collections.is_empty() || w.collections.iter().any(|c| c == collection))
            .map(|w| w.id.clone())
            .collect())
    }
    async fn insert(
        &self,
        hook: &Webhook,
        secret_enc: &str,
        _by: Option<&str>,
        audit: Audit,
    ) -> ApiResult<()> {
        locked(&self.hooks)?.push(StoredWebhook {
            webhook: hook.clone(),
            secret_enc: secret_enc.into(),
        });
        push(&self.log, audit);
        Ok(())
    }
    async fn update(&self, id: &str, patch: &WebhookPatch, audit: Audit) -> ApiResult<bool> {
        let mut all = locked(&self.hooks)?;
        let Some(h) = all.iter_mut().find(|h| h.webhook.id == id) else {
            return Ok(false);
        };
        let w = &mut h.webhook;
        w.name = patch.name.clone().unwrap_or_else(|| w.name.clone());
        w.url = patch.url.clone().unwrap_or_else(|| w.url.clone());
        w.collections = patch
            .collections
            .clone()
            .unwrap_or_else(|| w.collections.clone());
        w.events = patch.events.clone().unwrap_or_else(|| w.events.clone());
        w.enabled = patch.enabled.unwrap_or(w.enabled);
        push(&self.log, audit);
        Ok(true)
    }
    async fn set_secret(&self, id: &str, secret_enc: &str, audit: Audit) -> ApiResult<bool> {
        let mut all = locked(&self.hooks)?;
        let Some(h) = all.iter_mut().find(|h| h.webhook.id == id) else {
            return Ok(false);
        };
        h.secret_enc = secret_enc.into();
        push(&self.log, audit);
        Ok(true)
    }
    async fn delete(&self, id: &str, audit: Audit) -> ApiResult<bool> {
        let mut all = locked(&self.hooks)?;
        let before = all.len();
        all.retain(|h| h.webhook.id != id);
        let gone = all.len() < before;
        if gone {
            push(&self.log, audit);
        }
        Ok(gone)
    }
    async fn record(&self, attempt: &Delivery) -> ApiResult<()> {
        locked(&self.attempts)?.push(attempt.clone());
        Ok(())
    }
    async fn deliveries(&self, webhook: &str, limit: i64) -> ApiResult<Vec<Delivery>> {
        let mut all: Vec<Delivery> = locked(&self.attempts)?
            .iter()
            .filter(|d| d.webhook == webhook)
            .cloned()
            .collect();
        all.reverse();
        all.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(all)
    }
}
