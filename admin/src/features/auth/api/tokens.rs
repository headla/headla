//! `/tokens`: API tokens for apps and scripts.

use crate::api::typed::{bare, read, send};
use crate::app::state::{AppState, Rights};
use headla_wire::tokens::{ApiToken, NewToken};

/// Every token, newest first (never with a secret).
pub async fn all(st: AppState) -> Result<Vec<ApiToken>, String> {
    read(st, "/tokens").await
}

/// The tokens a page of another subject names. Empty for a person who may not read tokens, which are then not asked for
/// ([`Rights::ask`]), and when the read failed.
pub async fn to_name(st: AppState) -> Vec<ApiToken> {
    let tokens = Rights::ask(st, "headla:tokens", all(st)).await;
    tokens.unwrap_or_default()
}

/// Make a token. The answer holds its `secret`, which exists only this once.
/// `expires` is the exact moment it ends (RFC 3339), or empty for never.
pub async fn create(
    st: AppState,
    name: &str,
    role: &str,
    expires: &str,
) -> Result<ApiToken, String> {
    let body = NewToken {
        name: name.to_string(),
        role: role.to_string(),
        expires: Some(expires.trim().to_string()).filter(|e| !e.is_empty()),
    };
    send(st, "POST", "/tokens", &body).await
}

/// Revoke a token for good.
pub async fn revoke(st: AppState, id: &str) -> Result<(), String> {
    bare(st, "DELETE", &format!("/tokens/{id}")).await
}
