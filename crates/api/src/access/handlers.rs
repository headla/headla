//! `/roles`, `/permissions` (grants) and `/policies` (row policies).

use crate::access::access_policies::{attach, detach};
use crate::access::dto::{
    grant_json, holder_of, role_json, role_patch, row_policy_json, saved_words, GrantBody,
    NewRoleBody,
};
use crate::auth::handlers::account::{renewed, reported};
use crate::http::{
    error::ApiResult,
    extract::{Auth, ItemQuery, JsonBody, Lang, RawQuery},
    reply::Reply,
    state::AppState,
};
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, put};
use axum::Router;
use headla_core::ApiError;
use headla_services::SessionAfterSave;
use serde_json::Value;

pub fn roles() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(read).patch(update).delete(remove))
        .route("/{id}/access-policies/{policy}", put(attach).delete(detach))
}

pub fn permissions() -> Router<AppState> {
    Router::new()
        .route("/", get(grants).post(set_grant))
        .route("/{id}", delete(delete_grant))
}

pub fn policies() -> Router<AppState> {
    Router::new()
        .route("/", get(row_policies).post(create_policy))
        .route("/{id}", patch(update_policy).delete(delete_policy))
}

fn number(id: &str) -> Result<i64, ApiError> {
    id.parse().map_err(|_| ApiError::forbidden())
}

#[utoipa::path(get, path = "/roles", tag = "roles", params(crate::http::openapi::SortParams, crate::http::openapi::PageParams), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::access::Role>, description = "Every role with its members (a page of them with `limit`)")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    Lang(lang): Lang,
) -> ApiResult<Reply> {
    let list = s.services.roles.list_by(&q, &acc).await?;
    let shown = list.iter().map(|r| role_json(r, lang));
    Ok(Reply::data(shown.collect::<Vec<_>>()))
}

#[utoipa::path(get, path = "/roles/{id}", tag = "roles", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::Role>, description = "One role"), (status = 404, description = "No such role")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    Lang(lang): Lang,
) -> ApiResult<Reply> {
    Ok(Reply::data(role_json(
        &s.services.roles.get(&id, &acc).await?,
        lang,
    )))
}

#[utoipa::path(post, path = "/roles", tag = "roles", request_body = NewRoleBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::Role>, description = "The new role")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Lang(lang): Lang,
    JsonBody(b): JsonBody<NewRoleBody>,
) -> ApiResult<Reply> {
    let id = s.services.roles.create_with(&b.new_role()?, &acc).await?;
    Ok(Reply::data(role_json(
        &s.services.roles.find(&id).await?,
        lang,
    )))
}

#[utoipa::path(patch, path = "/roles/{id}", tag = "roles", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::Role>, description = "The changed role"), (status = 404, description = "No such role")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    Lang(lang): Lang,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    // Only the saved role tells a built-in one; a role that cannot be found is refused by the update itself.
    let saved = s.services.roles.find(&id).await;
    let patch = saved_words(
        role_patch(&b)?,
        saved.as_ref().map(|r| &r.role).map_err(Clone::clone),
    )?;
    s.services.roles.update(&id, &patch, &acc).await?;
    Ok(Reply::data(role_json(
        &s.services.roles.find(&id).await?,
        lang,
    )))
}

#[utoipa::path(delete, path = "/roles/{id}", tag = "roles", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "Deleted; every member of the role is signed out"), (status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::RenewedOrEnded>, description = "Deleted, and the caller held the role: a new access token and a new refresh token (cookie or answer) for this session; every other session of the caller is signed out. When renewing this session failed, `{\"session\": \"ended\"}`: sign in again. When the delete is saved but rebuilding the database policies fails, the error answer has `saved: true` and, when the caller held the role, the renewed session as its `session` member"), (status = 404, description = "No such role")))]
pub async fn remove(
    State(s): State<AppState>,
    Auth(acc): Auth,
    headers: axum::http::HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let deleted = s.services.roles.delete(&id, &acc).await?;
    let Some(raise) = deleted.own else {
        // The delete is saved even when the rebuild fails: the problem says so (#786).
        return Ok(match deleted.rebuilt {
            Ok(()) => Reply::NoContent.into_response(),
            Err(e) => reported(&s, (&acc, &headers), None, e).await,
        });
    };
    // The delete is saved: the caller's session is renewed first, and a failed rebuild is reported after it (#748).
    let renewal = s.services.auth.renew_raised(&acc, raise).await;
    let after = SessionAfterSave::of(&acc, renewal);
    Ok(match deleted.rebuilt {
        Ok(()) => renewed(&s, (&acc, &headers), after).await.into_response(),
        Err(e) => reported(&s, (&acc, &headers), Some(after), e).await,
    })
}

#[utoipa::path(get, path = "/permissions", tag = "roles", params(crate::access::dto::HolderQueryParams), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::access::Grant>, description = "Grants")))]
pub async fn grants(
    State(s): State<AppState>,
    Auth(acc): Auth,
    RawQuery(pairs): RawQuery,
) -> ApiResult<Reply> {
    let roles = &s.services.roles;
    let list = roles.grants_of(holder_of(&pairs), &acc).await?;
    Ok(Reply::data(list.iter().map(grant_json).collect::<Vec<_>>()))
}

#[utoipa::path(post, path = "/permissions", tag = "roles", request_body = GrantBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::Grant>, description = "The saved grant")))]
pub async fn set_grant(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<GrantBody>,
) -> ApiResult<Reply> {
    let roles = &s.services.roles;
    let id = roles.save_grant(b.asked(), &acc).await?.unwrap_or(0);
    Ok(Reply::data(grant_json(&roles.grant(id).await?)))
}

#[utoipa::path(delete, path = "/permissions/{id}", tag = "roles", security(("bearer" = []), ()), params(("id" = i64, Path)), responses((status = 204, description = "Deleted")))]
pub async fn delete_grant(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.roles.delete_grant(number(&id)?, &acc).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(get, path = "/policies", tag = "roles", params(crate::access::dto::HolderQueryParams), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::access::Policy>, description = "Row policies")))]
pub async fn row_policies(
    State(s): State<AppState>,
    Auth(acc): Auth,
    RawQuery(pairs): RawQuery,
) -> ApiResult<Reply> {
    let roles = &s.services.roles;
    let list = roles.row_policies_of(holder_of(&pairs), &acc).await?;
    Ok(Reply::data(
        list.iter().map(row_policy_json).collect::<Vec<_>>(),
    ))
}

#[utoipa::path(post, path = "/policies", tag = "roles", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::Policy>, description = "The new row policy")))]
pub async fn create_policy(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let id = s.services.roles.save_row_policy(None, &b, &acc).await?;
    Ok(Reply::data(row_policy_json(
        &s.services.roles.row_policy(id).await?,
    )))
}

#[utoipa::path(patch, path = "/policies/{id}", tag = "roles", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), params(("id" = i64, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::access::Policy>, description = "The changed row policy")))]
pub async fn update_policy(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let id = number(&id)?;
    s.services.roles.save_row_policy(Some(id), &b, &acc).await?;
    Ok(Reply::data(row_policy_json(
        &s.services.roles.row_policy(id).await?,
    )))
}

#[utoipa::path(delete, path = "/policies/{id}", tag = "roles", security(("bearer" = []), ()), params(("id" = i64, Path)), responses((status = 204, description = "Deleted")))]
pub async fn delete_policy(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services
        .roles
        .delete_row_policy(number(&id)?, &acc)
        .await?;
    Ok(Reply::NoContent)
}
