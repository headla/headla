//! ApiTokenService: tokens for apps and scripts. A token has a name, a role and
//! an optional end (an exact moment). Its secret is shown once, when it is made; only the
//! SHA-256 digest is stored. Requests with a token run under the role's grants
//! and row policies (see `AuthService`).

use crate::auth::token_digest;
use crate::shared::clock::now_secs;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_access::escapes_limits;
use headla_core::items::told;
use headla_core::*;
use headla_db::ApiTokenRepository;
use serde_json::json;
use std::sync::Arc;

/// A token that was just made, with its secret (this is the only time it exists in clear).
pub struct NewToken {
    pub token: ApiToken,
    pub secret: String,
}

impl std::fmt::Debug for NewToken {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewToken")
            .field("token", &"[redacted]")
            .field("secret", &"[redacted]")
            .finish()
    }
}

pub struct ApiTokenService {
    ctx: Arc<Context>,
    tokens: Arc<dyn ApiTokenRepository>,
}

crate::opaque_debug!(ApiTokenService);

impl CrudService for ApiTokenService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

impl ApiTokenService {
    pub fn new(ctx: Arc<Context>, tokens: Arc<dyn ApiTokenRepository>) -> ApiTokenService {
        ApiTokenService { ctx, tokens }
    }

    /// Every token, newest first (needs `headla:tokens` select).
    pub async fn list(&self, acc: &Caller) -> ApiResult<Vec<ApiToken>> {
        self.require(acc, "headla:tokens", "select").await?;
        self.tokens.list().await
    }

    /// Make a token (needs `headla:tokens` insert). Only a superuser may pick a
    /// role they don't hold themselves, or one without a block or an address list that another role of theirs has (issue #1854), so a
    /// token never grants more than its maker has.
    /// A token can't make tokens.
    pub async fn create(
        &self,
        name: &str,
        role: &str,
        expires: Option<&str>,
        acc: &Caller,
    ) -> ApiResult<NewToken> {
        let a = self.require(acc, "headla:tokens", "insert").await?;
        if acc.token.is_some() {
            return Err(ApiError::forbidden());
        }
        let name = check_token_name(name)?;
        let expires = check_expiry(expires, i64::try_from(now_secs()).unwrap_or(i64::MAX))?;
        let Some(role) = a.role_id(role) else {
            return Err(ApiError::field(
                "role",
                format!("Role \"{role}\" doesn't exist.", role = told(role)),
            ));
        };
        let role = role.as_str();
        if !acc.superuser && !acc.roles.iter().any(|r| r == role) {
            return Err(ApiError::field(
                "role",
                "You can only make a token for a role you hold yourself.",
            ));
        }
        if !acc.superuser && escapes_limits(&a, &acc.roles, role) {
            return Err(ApiError::field(
                "role",
                "Another role of yours (\"Signed in\" counts too) blocks something or limits the addresses you may use, and this role doesn't, so you can't make a token for it.",
            ));
        }
        let secret = format!("{TOKEN_PREFIX}{}", random_token());
        let token = ApiToken {
            id: headla_core::items::system_id(),
            name,
            role: role.to_string(),
            prefix: secret.chars().take(SHOWN_PREFIX_LEN).collect(),
            created: String::new(),
            expires,
            last_used: None,
            status: "active".into(),
        };
        let mut audit = Audit::new(acc, "create", "api_tokens", &token.id);
        audit.after =
            Some(json!({"name": token.name, "role": token.role, "expires": token.expires}));
        self.tokens
            .insert(&token, &token_digest(&secret), acc.user.as_deref(), audit)
            .await?;
        let token = self.tokens.get(&token.id).await?.unwrap_or(token);
        Ok(NewToken { token, secret })
    }

    /// Revoke a token for good (needs `headla:tokens` delete). It stays in the list.
    pub async fn revoke(&self, id: &str, acc: &Caller) -> ApiResult<()> {
        self.require(acc, "headla:tokens", "delete").await?;
        let mut audit = Audit::new(acc, "revoke", "api_tokens", id);
        audit.before = Some(json!({"status": "active"}));
        audit.after = Some(json!({"status": "revoked"}));
        if self.tokens.revoke(id, audit).await? {
            Ok(())
        } else {
            Err(ApiError::not_found(
                "This token doesn't exist or is already revoked.",
            ))
        }
    }
}

#[cfg(test)]
mod based_role_tests;
#[cfg(test)]
mod limits_tests;
#[cfg(test)]
#[path = "api_tokens_tests.rs"]
mod tests;
