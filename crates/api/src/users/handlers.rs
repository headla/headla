//! `/users`: list, read, create, change and delete users; `/users/me`.

use crate::auth::dto::account::{end_all_of, proof_of, session_json, ProofBody};
use crate::auth::dto::recovery::InviteBody;
use crate::auth::handlers::account::session_after;
use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ItemQuery, JsonBody, OptionalJson, SetupAuth};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::users::dto::{me_json, new_user, user_json, user_patch, NewUserBody};
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::Router;
use headla_core::Caller;
use headla_services::{OwnSession, SessionAfterSave, UserWithRoles};
use serde_json::{json, Value};
use std::collections::HashMap;

#[cfg(test)]
#[path = "handlers_tests.rs"]
mod tests;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/me", get(me).patch(update_me))
        .merge(super::preferences::routes())
        .merge(super::abilities::routes())
        .route("/invite", post(invite))
        .route("/{id}/invite", post(resend_invite))
        .route("/{id}/sessions", get(sessions).delete(end_all_sessions))
        .route(
            "/{id}/sessions/{session}",
            axum::routing::delete(end_session),
        )
        .route("/{id}/2fa", axum::routing::delete(reset_two_factor))
        .route("/{id}/unlock", post(unlock))
        .route("/{id}", get(read).patch(update).delete(delete))
}

#[utoipa::path(get, path = "/users/me", tag = "users", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::users::Me>, description = "The signed-in user")))]
pub async fn me(State(s): State<AppState>, SetupAuth(acc): SetupAuth) -> ApiResult<Reply> {
    let me = s.services.users.me(&acc).await?;
    Ok(Reply::data(me_json(&me)))
}

#[utoipa::path(patch, path = "/users/me", tag = "users", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::ChangedUser>, description = "The changed user; after a change of their own roles also `session`, new tokens for this session, or `\"ended\"` when renewing it failed (the change is saved; sign in again)"), (status = 409, description = "The person's roles changed after the request was checked: load the person again and repeat it; or the change takes away the last active administrator")))]
pub async fn update_me(
    State(s): State<AppState>,
    Auth(acc): Auth,
    headers: HeaderMap,
    JsonBody(b): JsonBody<headla_wire::users::UserChange>,
) -> ApiResult<Reply> {
    let id = acc
        .user
        .clone()
        .ok_or_else(headla_core::ApiError::forbidden)?;
    let own = s.services.users.update(&id, &user_patch(b), &acc).await?;
    changed_user(&s, (&acc, &headers), &id, own).await
}

/// The answer of a change of a user: the user, and when the caller changed their own roles (#574) `session`, the new access
/// token of their session; its new refresh token goes in the cookie, or in `session` for a client without one. The tokens from
/// before the change no longer work. The change is saved before the renewal: when renewing fails, `session` is `"ended"` and the
/// caller signs in again (#748). The session is renewed before the user is read again, so a failed read cannot lose it.
async fn changed_user(
    s: &AppState,
    (acc, headers): (&Caller, &HeaderMap),
    id: &str,
    own: OwnSession,
) -> ApiResult<Reply> {
    let renewal = s.services.auth.renew_own(acc, own).await.transpose();
    let session = match renewal {
        Some(r) => Some(session_after(s, (acc, headers), SessionAfterSave::of(acc, r)).await),
        None => None,
    };
    changed_answer(id, s.services.users.seen(id, acc).await, session)
}

/// The answer of a saved change of the user `id`, read again as `read`, with the caller's own `session` (its value and headers)
/// when the change renewed it. A failed read of a change that renewed the session is logged and answers the user's id with the
/// session: the change is saved and the caller must get their tokens, or learn that the session ended.
fn changed_answer(
    id: &str,
    read: Result<UserWithRoles, headla_core::ApiError>,
    session: Option<(Value, Vec<(&'static str, String)>)>,
) -> ApiResult<Reply> {
    let mut data = match (read, &session) {
        (Ok(user), _) => user_json(&user),
        (Err(e), None) => return Err(e.into()),
        (Err(e), Some(_)) => {
            tracing::warn!(user = id, error = %e, "change saved; reading the user again failed");
            json!({ "id": id })
        }
    };
    let Some((value, extra)) = session else {
        return Ok(Reply::data(data));
    };
    data["session"] = value;
    Ok(Reply::data(data).with(extra))
}

#[utoipa::path(get, path = "/users", tag = "users", params(crate::http::openapi::SortParams, crate::http::openapi::PageParams), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::users::User>, description = "Every user (a page of them with `limit`), each with the fields the caller may read (a grant to read people can be limited to some fields; the others are left out). A sort or filter by a hidden field is refused")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
) -> ApiResult<Reply> {
    let list = s.services.users.list_by(&q, &acc).await?;
    Ok(Reply::data(list.iter().map(user_json).collect::<Vec<_>>()))
}

#[utoipa::path(get, path = "/users/{id}", tag = "users", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::users::User>, description = "One user, with the fields the caller may read")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    Ok(Reply::data(user_json(
        &s.services.users.get(&id, &acc).await?,
    )))
}

#[utoipa::path(post, path = "/users", tag = "users", request_body = NewUserBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::users::User>, description = "The new user")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<NewUserBody>,
) -> ApiResult<Reply> {
    let id = s.services.users.create(new_user(b), &acc).await?;
    Ok(Reply::data(user_json(
        &s.services.users.seen(&id, &acc).await?,
    )))
}

#[utoipa::path(patch, path = "/users/{id}", tag = "users", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::ChangedUser>, description = "The changed user. A change of the roles signs the person out everywhere; a person who changed their own roles also gets `session`, new tokens for this session, or `\"ended\"` when renewing it failed (the change is saved; sign in again)"), (status = 409, description = "The person's roles changed after the request was checked: load the person again and repeat it; or the new email address belongs to another user; or the change takes away the last active administrator")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    headers: HeaderMap,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<headla_wire::users::UserChange>,
) -> ApiResult<Reply> {
    let own = s.services.users.update(&id, &user_patch(b), &acc).await?;
    changed_user(&s, (&acc, &headers), &id, own).await
}

#[utoipa::path(delete, path = "/users/{id}", tag = "users", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "Deleted"), (status = 409, description = "The person's roles changed after the request was checked: load the person again and repeat it; or the change takes away the last active administrator")))]
pub async fn delete(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.users.delete(&id, &acc).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(post, path = "/users/invite", tag = "users", request_body = InviteBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::users::User>, description = "The invited user (status invited); the invite is queued by email"), (status = 409, description = "Email is not set up")))]
pub async fn invite(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<InviteBody>,
) -> ApiResult<Reply> {
    let id = s.services.users.invite(b.into(), &acc).await?;
    Ok(Reply::data(user_json(
        &s.services.users.seen(&id, &acc).await?,
    )))
}

#[utoipa::path(post, path = "/users/{id}/invite", tag = "users", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "A new invite link was queued"), (status = 409, description = "Already accepted; or email is not set up; or the person's roles changed after the request was checked: load the person again and repeat it")))]
pub async fn resend_invite(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.users.resend_invite(&id, &acc).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(get, path = "/users/{id}/sessions", tag = "users", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::List<headla_wire::auth::Session>, description = "A person's sessions: device, address, created and last active")))]
pub async fn sessions(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    let list = s.services.sessions.list_for(&id, &acc).await?;
    Ok(Reply::data(
        list.iter().map(session_json).collect::<Vec<_>>(),
    ))
}

#[utoipa::path(delete, path = "/users/{id}/sessions/{session}", tag = "users", request_body = Option<ProofBody>, security(("bearer" = []), ()), params(("id" = String, Path), ("session" = String, Path)), responses((status = 204, description = "Signed out"), (status = 409, description = "The person's roles changed after the request was checked: load the person again and repeat it")))]
pub async fn end_session(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((id, session)): Path<(String, String)>,
    OptionalJson(b): OptionalJson<ProofBody>,
) -> ApiResult<Reply> {
    s.services
        .sessions
        .end(&id, &session, (&acc, proof_of(&b)))
        .await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(delete, path = "/users/{id}/sessions", tag = "users", request_body = Option<ProofBody>, security(("bearer" = []), ()), params(("id" = String, Path), ("return" = Option<String>, Query, description = "`count`: answer 200 with how many sessions ended")), responses((status = 204, description = "Every session of the person is signed out. With `return=count` the answer is 200 and says how many ended (`ended`)"), (status = 200, body = crate::http::openapi::Data<headla_wire::auth::SessionsEnded>, description = "With `return=count`: how many sessions ended (`ended`)"), (status = 409, description = "The person's roles changed after the request was checked: load the person again and repeat it")))]
pub async fn end_all_sessions(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    Query(ask): Query<HashMap<String, String>>,
    OptionalJson(b): OptionalJson<ProofBody>,
) -> ApiResult<Reply> {
    end_all_of(&s, (&acc, &id), (&b, &ask)).await
}

#[utoipa::path(delete, path = "/users/{id}/2fa", tag = "users", request_body = Option<ProofBody>, security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "Two-factor sign-in is off for the person (lost device) and they are signed out everywhere; the body holds the password, or a code, of the administrator"), (status = 400, description = "No or wrong password or code"), (status = 403, description = "No update grant on users, or the caller's own account (turned off through /auth/2fa/disable)"), (status = 409, description = "The person's roles changed after the request was checked: load the person again and repeat it")))]
pub async fn reset_two_factor(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    OptionalJson(b): OptionalJson<ProofBody>,
) -> ApiResult<Reply> {
    s.services
        .two_factor
        .reset(&id, (&acc, proof_of(&b)))
        .await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(post, path = "/users/{id}/unlock", tag = "users", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "The account lock of the person is lifted (an account that is not locked is left as it is)"), (status = 409, description = "The person's roles changed after the request was checked: load the person again and repeat it")))]
pub async fn unlock(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.users.unlock(&id, &acc).await?;
    Ok(Reply::NoContent)
}
