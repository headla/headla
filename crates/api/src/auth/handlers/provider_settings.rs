//! `/auth/providers`: what an administrator sets for each sign-in provider (issue #127). The client secret is written here and never read
//! back: the answer says only whether one is saved. Reading needs `update` on `headla:settings` without a column list, saving an administrator
//! (issue #1850).

use crate::http::prelude::*;
use axum::routing::{get, put};
use headla_services::{ProviderChange, ProviderView};
use headla_wire::providers::{ProviderChange as Body, ProviderSettings};
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/providers", get(list))
        .route("/providers/{id}", put(save))
}

fn shown(v: ProviderView) -> ProviderSettings {
    ProviderSettings {
        id: v.id,
        label: v.label,
        kind: v.kind.to_string(),
        enabled: v.enabled,
        client_id: v.client_id,
        secret_saved: v.secret_saved,
        issuer: v.issuer,
        default_issuer: v.default_issuer,
        signup_enabled: v.signup_enabled,
        signup_role: v.signup_role,
        allowed_domains: v.allowed_domains,
        trust_mfa: v.trust_mfa,
        redirect_uri: v.redirect_uri,
    }
}

#[utoipa::path(get, path = "/auth/providers", tag = "auth", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::providers::ProviderSettings>, description = "Every sign-in provider with what is set for it (never the client secret)"), (status = 403, description = "The caller may not change settings, or only some of them")))]
pub async fn list(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let all: Vec<ProviderSettings> = s
        .services
        .auth
        .provider_settings(&acc)
        .await?
        .into_iter()
        .map(shown)
        .collect();
    Ok(Reply::data(
        serde_json::to_value(all).unwrap_or(Value::Null),
    ))
}

#[utoipa::path(put, path = "/auth/providers/{id}", tag = "auth", request_body = Body, security(("bearer" = []), ()), params(("id" = String, Path, description = "The provider's id")), responses((status = 200, body = crate::http::openapi::Data<headla_wire::providers::ProviderSettings>, description = "The provider as saved"), (status = 400, description = "A value is not valid, or the provider cannot be turned on yet"), (status = 403, description = "The caller is no administrator")))]
pub async fn save(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<Body>,
) -> ApiResult<Reply> {
    let change = ProviderChange {
        enabled: b.enabled,
        client_id: b.client_id,
        client_secret: b.client_secret,
        issuer: b.issuer,
        signup_enabled: b.signup_enabled,
        signup_role: b.signup_role,
        allowed_domains: b.allowed_domains,
        trust_mfa: b.trust_mfa,
    };
    let saved = s.services.auth.save_provider(&acc, &id, &change).await?;
    Ok(Reply::data(
        serde_json::to_value(shown(saved)).unwrap_or(Value::Null),
    ))
}
