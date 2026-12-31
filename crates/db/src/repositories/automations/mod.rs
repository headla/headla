//! The webhook repository: the webhooks (with their signing keys sealed by the caller) and the record of every attempt to deliver.
//! A webhook is written with its activity entry in one transaction; a delivery record is not an audited change and keeps only the
//! newest rows of its webhook.

use crate::repositories::shared::rows::{
    audited_change, audited_insert, json_all, json_one, json_query, parse,
};
use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::*;
use serde_json::Value;

const STAMP: &str = "'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'";

/// A webhook as JSON, timestamps in UTC.
fn hook_sql() -> String {
    format!(
        "jsonb_build_object('id', id, 'name', name, 'url', url, 'collections', to_jsonb(collections), 'events', to_jsonb(events),
            'enabled', enabled, 'created', to_char(created AT TIME ZONE 'UTC', {STAMP}), 'updated', to_char(updated AT TIME ZONE 'UTC', {STAMP}))"
    )
}

/// An attempt as JSON, timestamps in UTC.
fn delivery_sql() -> String {
    format!(
        "jsonb_build_object('id', id, 'webhook', webhook_id, 'delivery', delivery, 'event', event, 'collection', collection, 'item', item,
            'attempt', attempt, 'status', status, 'http_status', http_status, 'error', error,
            'at', to_char(at AT TIME ZONE 'UTC', {STAMP}), 'duration_ms', duration_ms)"
    )
}

/// A webhook with the sealed key that signs its deliveries.
#[derive(Clone)]
pub struct StoredWebhook {
    pub webhook: Webhook,
    pub secret_enc: String,
}

impl std::fmt::Debug for StoredWebhook {
    /// The key is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredWebhook")
            .field("webhook", &self.webhook)
            .field("secret_enc", &"[redacted]")
            .finish()
    }
}

#[async_trait]
pub trait WebhookRepository: Send + Sync {
    /// Every webhook, newest first.
    async fn list(&self) -> ApiResult<Vec<Webhook>>;
    async fn get(&self, id: &str) -> ApiResult<Option<Webhook>>;
    /// A webhook with its sealed key, to sign a delivery.
    async fn stored(&self, id: &str) -> ApiResult<Option<StoredWebhook>>;
    /// The ids of the switched-on webhooks that listen to the webhook event `event` (`created`) of `collection`.
    async fn listening(&self, event: &str, collection: &str) -> ApiResult<Vec<String>>;
    async fn insert(
        &self,
        hook: &Webhook,
        secret_enc: &str,
        created_by: Option<&str>,
        audit: Audit,
    ) -> ApiResult<()>;
    /// Apply a change; false when there is no such webhook.
    async fn update(&self, id: &str, patch: &WebhookPatch, audit: Audit) -> ApiResult<bool>;
    /// Replace the signing key; false when there is no such webhook.
    async fn set_secret(&self, id: &str, secret_enc: &str, audit: Audit) -> ApiResult<bool>;
    /// Delete a webhook with its deliveries; false when there is none.
    async fn delete(&self, id: &str, audit: Audit) -> ApiResult<bool>;
    /// Keep the record of one attempt (and forget the oldest ones of the webhook beyond [`KEEP_DELIVERIES`]).
    async fn record(&self, attempt: &Delivery) -> ApiResult<()>;
    /// The newest attempts of a webhook, newest first.
    async fn deliveries(&self, webhook: &str, limit: i64) -> ApiResult<Vec<Delivery>>;
}

#[derive(Debug)]
pub struct PgWebhookRepository {
    pub db: Db,
}

#[async_trait]
impl WebhookRepository for PgWebhookRepository {
    async fn list(&self) -> ApiResult<Vec<Webhook>> {
        let sql = format!(
            "SELECT {} FROM headla_webhooks ORDER BY created DESC, id",
            hook_sql()
        );
        json_all(&self.db, json_query(sql)).await
    }

    async fn get(&self, id: &str) -> ApiResult<Option<Webhook>> {
        let sql = format!("SELECT {} FROM headla_webhooks WHERE id = $1", hook_sql());
        json_one(&self.db, json_query(sql).bind(id)).await
    }

    async fn stored(&self, id: &str) -> ApiResult<Option<StoredWebhook>> {
        let sql = format!(
            "SELECT jsonb_build_object('hook', {}, 'secret', secret_enc) FROM headla_webhooks WHERE id = $1",
            hook_sql()
        );
        let row: Option<Value> = json_one(&self.db, json_query(sql).bind(id)).await?;
        Ok(row.and_then(|v| {
            Some(StoredWebhook {
                secret_enc: v["secret"].as_str()?.to_string(),
                webhook: parse(v["hook"].clone())?,
            })
        }))
    }

    async fn listening(&self, event: &str, collection: &str) -> ApiResult<Vec<String>> {
        sqlx::query_scalar(
            "SELECT id FROM headla_webhooks
             WHERE enabled AND $1 = ANY(events) AND (cardinality(collections) = 0 OR $2 = ANY(collections))
             ORDER BY created, id",
        )
        .bind(event)
        .bind(collection)
        .fetch_all(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))
    }

    async fn insert(
        &self,
        hook: &Webhook,
        secret_enc: &str,
        created_by: Option<&str>,
        audit: Audit,
    ) -> ApiResult<()> {
        let q = sqlx::query(
            "INSERT INTO headla_webhooks (id, name, url, collections, events, enabled, secret_enc, created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(&hook.id)
        .bind(&hook.name)
        .bind(&hook.url)
        .bind(&hook.collections)
        .bind(&hook.events)
        .bind(hook.enabled)
        .bind(secret_enc)
        .bind(created_by);
        audited_insert(&self.db, q, &audit).await
    }

    async fn update(&self, id: &str, patch: &WebhookPatch, audit: Audit) -> ApiResult<bool> {
        let q = sqlx::query(
            "UPDATE headla_webhooks SET name = COALESCE($2, name), url = COALESCE($3, url),
                 collections = COALESCE($4, collections), events = COALESCE($5, events),
                 enabled = COALESCE($6, enabled), updated = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(&patch.name)
        .bind(&patch.url)
        .bind(&patch.collections)
        .bind(&patch.events)
        .bind(patch.enabled);
        audited_change(&self.db, q, &audit).await
    }

    async fn set_secret(&self, id: &str, secret_enc: &str, audit: Audit) -> ApiResult<bool> {
        let q = sqlx::query(
            "UPDATE headla_webhooks SET secret_enc = $2, updated = now() WHERE id = $1",
        )
        .bind(id)
        .bind(secret_enc);
        audited_change(&self.db, q, &audit).await
    }

    async fn delete(&self, id: &str, audit: Audit) -> ApiResult<bool> {
        let q = sqlx::query("DELETE FROM headla_webhooks WHERE id = $1").bind(id);
        audited_change(&self.db, q, &audit).await
    }

    async fn record(&self, a: &Delivery) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query(
            "INSERT INTO headla_webhook_deliveries
                 (id, webhook_id, delivery, event, collection, item, attempt, status, http_status, error, duration_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(&a.id)
        .bind(&a.webhook)
        .bind(&a.delivery)
        .bind(&a.event)
        .bind(&a.collection)
        .bind(&a.item)
        .bind(a.attempt as i32)
        .bind(&a.status)
        .bind(a.http_status.map(i32::from))
        .bind(&a.error)
        .bind(i64::try_from(a.duration_ms).unwrap_or(i64::MAX))
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
        sqlx::query(
            "DELETE FROM headla_webhook_deliveries WHERE webhook_id = $1 AND id NOT IN
                 (SELECT id FROM headla_webhook_deliveries WHERE webhook_id = $1 ORDER BY at DESC, id DESC LIMIT $2)",
        )
        .bind(&a.webhook)
        .bind(KEEP_DELIVERIES)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
        tx.commit().await.map_err(|e| db_err(e, true))
    }

    async fn deliveries(&self, webhook: &str, limit: i64) -> ApiResult<Vec<Delivery>> {
        let sql = format!(
            "SELECT {} FROM headla_webhook_deliveries WHERE webhook_id = $1 ORDER BY at DESC, id DESC LIMIT $2",
            delivery_sql()
        );
        let q = json_query(sql)
            .bind(webhook)
            .bind(limit.clamp(1, KEEP_DELIVERIES));
        json_all(&self.db, q).await
    }
}
