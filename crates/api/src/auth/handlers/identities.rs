//! The ways a signed-in person signs in (issue #127): list them, link a provider, prove again with a provider, unlink one, add a password
//! to an account a provider made, and finish a provider sign-in that waited for the code of the second factor. Linking and unlinking need
//! proof that the person is who they say (the password or a code, or a fresh sign-in with a linked provider).

use crate::auth::handlers::providers::begun;
use crate::auth::handlers::refresh;
use crate::http::cookie;
use crate::http::extract::{parse_id, ClientOrigin};
use crate::http::prelude::*;
use axum::routing::{get, post};
use headla_services::Fresh;
use headla_wire::providers::{AddPassword, Fresh as FreshBody, Linked, Pending, SignInMethods};
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/identities", get(list))
        .route("/identities/link", post(link))
        .route("/identities/fresh", post(fresh))
        .route("/identities/{id}/unlink", post(unlink))
        .route("/password/add", post(add_password))
        .route("/pending", post(pending))
}

fn given(b: &FreshBody) -> Fresh {
    Fresh {
        password: b.password.clone(),
        code: b.code.clone(),
        ticket: b.ticket.clone(),
    }
}

#[utoipa::path(get, path = "/auth/identities", tag = "auth", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::providers::SignInMethods>, description = "How the signed-in person signs in: whether there is a password, and the linked providers")))]
pub async fn list(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let m = s.services.auth.sign_in_methods(&acc).await?;
    let providers = m
        .providers
        .into_iter()
        .map(|i| Linked {
            id: i.id,
            label: s
                .services
                .auth
                .method(&i.provider)
                .map_or(i.provider.clone(), |m| m.meta().label.to_string()),
            provider: i.provider,
            email: i.email,
            created: i.created,
        })
        .collect();
    let body = SignInMethods {
        has_password: m.has_password,
        providers,
    };
    Ok(Reply::data(
        serde_json::to_value(body).unwrap_or(Value::Null),
    ))
}

#[utoipa::path(post, path = "/auth/identities/link", tag = "auth", request_body = FreshBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::providers::Redirect>, description = "The address of the provider to send the person to, after they proved who they are"), (status = 403, description = "Not proved, or the provider is not turned on")))]
pub async fn link(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<FreshBody>,
) -> ApiResult<Reply> {
    let started = s
        .services
        .auth
        .start_link(&acc, &b.provider, &given(&b))
        .await?;
    Ok(begun(&s, &started))
}

#[utoipa::path(post, path = "/auth/identities/fresh", tag = "auth", request_body = FreshBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::providers::Redirect>, description = "The address of a linked provider to sign in with again; the sign-in gives a ticket for a link, an unlink or a new password")))]
pub async fn fresh(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<FreshBody>,
) -> ApiResult<Reply> {
    let started = s.services.auth.start_fresh(&acc, &b.provider).await?;
    Ok(begun(&s, &started))
}

#[utoipa::path(post, path = "/auth/identities/{id}/unlink", tag = "auth", request_body = FreshBody, security(("bearer" = []), ()), params(("id" = i64, Path, description = "The linked provider's id")), responses((status = 204, description = "Unlinked"), (status = 409, description = "That is the last way to sign in")))]
pub async fn unlink(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ClientOrigin(from): ClientOrigin,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<FreshBody>,
) -> ApiResult<Reply> {
    let id = parse_id(&id)?;
    s.services.auth.unlink(&acc, id, &given(&b), from).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(post, path = "/auth/password/add", tag = "auth", request_body = AddPassword, security(("bearer" = []), ()), responses((status = 204, description = "The password is added to the account"), (status = 409, description = "The account has a password already")))]
pub async fn add_password(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<AddPassword>,
) -> ApiResult<Reply> {
    s.services
        .auth
        .add_password(&acc, &b.ticket, &b.password)
        .await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(post, path = "/auth/pending", tag = "auth", request_body = Pending, responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::AccessToken>, description = "An access token: the code of the second factor finished a provider sign-in"), (status = 401, description = "The ticket is not valid, or the code is wrong"), (status = 403, description = "With the `X-Headla-CSRF` header (a browser): the person's roles do not let them use the admin; without it they sign in to the API (application/problem+json)")))]
pub async fn pending(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    headers: HeaderMap,
    JsonBody(b): JsonBody<Pending>,
) -> ApiResult<Reply> {
    let cookie_mode = headers.contains_key(cookie::CSRF_HEADER);
    if cookie_mode {
        cookie::check_csrf(&headers)?;
    }
    let ip = from.ip.clone();
    let t = s
        .services
        .auth
        .finish_pending(&b.ticket, &b.otp, from)
        .await?;
    let (body, extra) = if cookie_mode {
        refresh::in_browser(&s, &t, ip.as_deref()).await?
    } else {
        refresh::in_answer(&t)
    };
    Ok(Reply::data(body).with(extra))
}
