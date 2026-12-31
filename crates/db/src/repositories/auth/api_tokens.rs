//! The API token repository: tokens for apps and scripts, stored as SHA-256
//! digests of their secrets.

use crate::repositories::shared::rows::{
    audited_change, audited_insert, json_all, json_one, json_query, parse,
};
use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::*;
use serde_json::Value;

/// A token as JSON: timestamps in UTC (`expires` with a fraction when it has one), and the status worked out by the database clock.
const TOKEN: &str = "jsonb_build_object('id', id, 'name', name, 'role', role_id, 'prefix', prefix,
    'created', to_char(created AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
    'expires', regexp_replace(to_char(expires AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US'), '\\.?0+$', '') || 'Z',
    'last_used', to_char(last_used AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
    'status', CASE WHEN revoked IS NOT NULL THEN 'revoked'
                   WHEN expires IS NOT NULL AND expires <= now() THEN 'expired'
                   ELSE 'active' END)";

#[async_trait]
pub trait ApiTokenRepository: Send + Sync {
    /// Every token, newest first (revoked ones too).
    async fn list(&self) -> ApiResult<Vec<ApiToken>>;
    /// Store a new token. `expires` is the moment it ends (RFC 3339): at that moment it is over.
    async fn insert(
        &self,
        token: &ApiToken,
        hash: &str,
        created_by: Option<&str>,
        audit: Audit,
    ) -> ApiResult<()>;
    /// The token with this digest, whatever its status.
    async fn by_hash(&self, hash: &str) -> ApiResult<Option<StoredToken>>;
    /// One token by id.
    async fn get(&self, id: &str) -> ApiResult<Option<ApiToken>>;
    /// Mark a token revoked; false when there is none or it was revoked already.
    async fn revoke(&self, id: &str, audit: Audit) -> ApiResult<bool>;
    /// Remember a use, at most once a minute per token.
    async fn touch(&self, id: &str) -> ApiResult<()>;
}

#[derive(Debug)]
pub struct PgApiTokenRepository {
    pub db: Db,
}

#[async_trait]
impl ApiTokenRepository for PgApiTokenRepository {
    async fn list(&self) -> ApiResult<Vec<ApiToken>> {
        let sql = format!("SELECT {TOKEN} FROM headla_api_tokens ORDER BY created DESC, id");
        json_all(&self.db, json_query(sql)).await
    }

    async fn insert(
        &self,
        token: &ApiToken,
        hash: &str,
        created_by: Option<&str>,
        audit: Audit,
    ) -> ApiResult<()> {
        let q = sqlx::query(
            "INSERT INTO headla_api_tokens (id, name, role_id, token_hash, prefix, created_by, expires)
             VALUES ($1, $2, $3, $4, $5, $6, $7::text::timestamptz)",
        )
        .bind(&token.id)
        .bind(&token.name)
        .bind(&token.role)
        .bind(hash)
        .bind(&token.prefix)
        .bind(created_by)
        .bind(&token.expires);
        audited_insert(&self.db, q, &audit).await
    }

    async fn by_hash(&self, hash: &str) -> ApiResult<Option<StoredToken>> {
        let sql = format!(
            "SELECT jsonb_build_object('token', {TOKEN}, 'hash', token_hash, 'person', created_by)
             FROM headla_api_tokens WHERE token_hash = $1"
        );
        let row: Option<Value> = json_one(&self.db, json_query(sql).bind(hash)).await?;
        Ok(row.and_then(|v| {
            let hash = v["hash"].as_str()?.to_string();
            Some(StoredToken {
                token: parse(v["token"].clone())?,
                hash,
                person: v["person"].as_str().map(String::from),
            })
        }))
    }

    async fn get(&self, id: &str) -> ApiResult<Option<ApiToken>> {
        let sql = format!("SELECT {TOKEN} FROM headla_api_tokens WHERE id = $1");
        json_one(&self.db, json_query(sql).bind(id)).await
    }

    async fn revoke(&self, id: &str, audit: Audit) -> ApiResult<bool> {
        let q = sqlx::query(
            "UPDATE headla_api_tokens SET revoked = now() WHERE id = $1 AND revoked IS NULL",
        )
        .bind(id);
        audited_change(&self.db, q, &audit).await
    }

    async fn touch(&self, id: &str) -> ApiResult<()> {
        sqlx::query(
            "UPDATE headla_api_tokens SET last_used = now()
             WHERE id = $1 AND (last_used IS NULL OR last_used < now() - interval '1 minute')",
        )
        .bind(id)
        .execute(&self.db.pool)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, true))
    }
}
