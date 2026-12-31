//! The provider repositories (issue #127): the settings an administrator gives each sign-in provider (the client secret sealed with the
//! keyring, never read back in clear by the API), and the sign-ins in flight (the `state`, nonce and PKCE verifier of a redirect, each
//! used once and before it expires; only the digest of the `state` is stored).

use crate::{commit, db_err, Db};
use async_trait::async_trait;
use headla_core::*;

/// What an administrator set for a provider.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct ProviderRow {
    pub id: String,
    pub enabled: bool,
    pub client_id: String,
    /// The client secret, sealed (`SecretBox`); None: none saved.
    pub client_secret_enc: Option<String>,
    pub issuer: String,
    pub signup_enabled: bool,
    pub signup_role: String,
    pub allowed_domains: Vec<String>,
    pub trust_mfa: bool,
}

impl std::fmt::Debug for ProviderRow {
    /// The sealed secret is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderRow")
            .field("id", &self.id)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

type Columns = (
    String,
    bool,
    String,
    Option<String>,
    String,
    bool,
    String,
    Vec<String>,
    bool,
);

const SELECT: &str = "SELECT id, enabled, client_id, client_secret_enc, issuer, signup_enabled, signup_role, allowed_domains, trust_mfa FROM headla_auth_providers";

fn row_of(c: Columns) -> ProviderRow {
    ProviderRow {
        id: c.0,
        enabled: c.1,
        client_id: c.2,
        client_secret_enc: c.3,
        issuer: c.4,
        signup_enabled: c.5,
        signup_role: c.6,
        allowed_domains: c.7,
        trust_mfa: c.8,
    }
}

#[async_trait]
pub trait ProviderRepository: Send + Sync {
    async fn get(&self, id: &str) -> ApiResult<Option<ProviderRow>>;
    async fn all(&self) -> ApiResult<Vec<ProviderRow>>;
    /// Save the settings of a provider (made when it is the first time) with the entry of `audit`.
    async fn save(&self, row: &ProviderRow, audit: Audit) -> ApiResult<()>;
}

/// A sign-in in flight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    pub provider: String,
    /// `sign_in`, `link` or `fresh`.
    pub intent: String,
    pub nonce: String,
    pub verifier: String,
    pub user_id: Option<String>,
    pub remember: bool,
    /// The digest of the secret the starting browser holds in a cookie.
    pub binding_hash: String,
}

#[async_trait]
pub trait FlowRepository: Send + Sync {
    /// Store a flow under the digest of its `state`, valid for `ttl_secs`; the flows that ran out are cleared.
    async fn create(&self, state_hash: &str, flow: &Flow, ttl_secs: u64) -> ApiResult<()>;
    /// Use a flow up when it exists and has not expired; None otherwise. Two callbacks with one `state` never both succeed.
    async fn take(&self, state_hash: &str) -> ApiResult<Option<Flow>>;
}

#[derive(Debug)]
pub struct PgProviderRepository {
    pub db: Db,
}

#[async_trait]
impl ProviderRepository for PgProviderRepository {
    async fn get(&self, id: &str) -> ApiResult<Option<ProviderRow>> {
        let sql = format!("{SELECT} WHERE id = $1");
        let found: Option<Columns> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))?;
        Ok(found.map(row_of))
    }

    async fn all(&self) -> ApiResult<Vec<ProviderRow>> {
        let sql = format!("{SELECT} ORDER BY id");
        let rows: Vec<Columns> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .fetch_all(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))?;
        Ok(rows.into_iter().map(row_of).collect())
    }

    async fn save(&self, r: &ProviderRow, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        sqlx::query(
            "INSERT INTO headla_auth_providers
                 (id, enabled, client_id, client_secret_enc, issuer, signup_enabled, signup_role, allowed_domains, trust_mfa)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (id) DO UPDATE SET enabled = $2, client_id = $3, client_secret_enc = $4, issuer = $5,
                 signup_enabled = $6, signup_role = $7, allowed_domains = $8, trust_mfa = $9",
        )
        .bind(&r.id)
        .bind(r.enabled)
        .bind(&r.client_id)
        .bind(&r.client_secret_enc)
        .bind(&r.issuer)
        .bind(r.signup_enabled)
        .bind(&r.signup_role)
        .bind(&r.allowed_domains)
        .bind(r.trust_mfa)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
        commit(tx, &audit).await
    }
}

#[derive(Debug)]
pub struct PgFlowRepository {
    pub db: Db,
}

#[async_trait]
impl FlowRepository for PgFlowRepository {
    async fn create(&self, state_hash: &str, f: &Flow, ttl_secs: u64) -> ApiResult<()> {
        sqlx::query("DELETE FROM headla_auth_flows WHERE expires < now()")
            .execute(&self.db.pool)
            .await
            .map_err(|e| db_err(e, true))?;
        sqlx::query(
            "INSERT INTO headla_auth_flows (state_hash, provider, intent, nonce, verifier, user_id, remember, binding_hash, expires)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now() + make_interval(secs => $9))",
        )
        .bind(state_hash)
        .bind(&f.provider)
        .bind(&f.intent)
        .bind(&f.nonce)
        .bind(&f.verifier)
        .bind(&f.user_id)
        .bind(f.remember)
        .bind(&f.binding_hash)
        .bind(ttl_secs as f64)
        .execute(&self.db.pool)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, true))
    }

    async fn take(&self, state_hash: &str) -> ApiResult<Option<Flow>> {
        let found: Option<(String, String, String, String, Option<String>, bool, String)> =
            sqlx::query_as(
                "DELETE FROM headla_auth_flows WHERE state_hash = $1 AND expires > now()
             RETURNING provider, intent, nonce, verifier, user_id, remember, binding_hash",
            )
            .bind(state_hash)
            .fetch_optional(&self.db.pool)
            .await
            .map_err(|e| db_err(e, true))?;
        Ok(found.map(
            |(provider, intent, nonce, verifier, user_id, remember, binding_hash)| Flow {
                provider,
                intent,
                nonce,
                verifier,
                user_id,
                remember,
                binding_hash,
            },
        ))
    }
}
