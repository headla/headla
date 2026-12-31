//! `/setup`: the first-run setup. While the project has no superuser this is
//! the only endpoint that answers; once it ran, it answers `SETUP_CLOSED`.
//!
//! It asks for no sign-in, and a fresh server is often reached through an SSH tunnel on `localhost`, so any page open in the same
//! browser could send it first. It takes a request of its own page or of a program only (issue #1862), and `middleware/cors.rs` gives no
//! website a permission for it. A page can also give its own name the address of this server (DNS rebinding), so from a browser the host has
//! to be one that can be the server's own (issue #1891).

use crate::http::cookie;
use crate::http::error::ApiResult;
use crate::http::extract::{ClientOrigin, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::State;
use axum::http::{header, HeaderMap};
use axum::routing::get;
use axum::Router;
use headla_core::net::own_host::is_own_host;
use headla_core::ApiError;
use headla_wire::tokens::{SetupDone, SetupStatus};
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(status).post(complete))
}

pub use headla_wire::tokens::NewSetup as SetupBody;

#[utoipa::path(get, path = "/setup", tag = "setup", responses((status = 200, body = crate::http::openapi::Data<headla_wire::tokens::SetupStatus>, description = "Whether the project still needs its first-run setup")))]
pub async fn status(State(s): State<AppState>) -> ApiResult<Reply> {
    let needed = s.services.setup.needed().await?;
    let status = SetupStatus {
        needed,
        password_min_length: u32::try_from(headla_core::DEFAULT_MIN_WITHOUT_TWO_FACTOR)
            .unwrap_or(u32::MAX),
    };
    Ok(Reply::data(
        serde_json::to_value(status).unwrap_or(Value::Null),
    ))
}

#[utoipa::path(post, path = "/setup", tag = "setup", request_body = SetupBody, responses((status = 200, body = crate::http::openapi::Data<headla_wire::tokens::SetupDone>, description = "The first superuser exists; sign in with it"), (status = 400, description = "Invalid name, email or password (application/problem+json)"), (status = 403, description = "The request comes from a page of another website, or from a browser at a host name that is not an IP address, `localhost` or the host of `HEADLA_PUBLIC_URL` (application/problem+json)"), (status = 409, description = "Setup is already done (SETUP_CLOSED)")))]
pub async fn complete(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    headers: HeaderMap,
    JsonBody(b): JsonBody<SetupBody>,
) -> ApiResult<Reply> {
    cookie::from_own_page(&headers)?;
    at_own_host(&headers, &s.services.ctx.public_url)?;
    s.services
        .setup
        .complete(
            &b.project_name,
            &b.email,
            &b.password,
            from,
            b.check_breached_passwords.unwrap_or(false),
        )
        .await?;
    let done = serde_json::to_value(SetupDone { done: true });
    Ok(Reply::data(done.unwrap_or(Value::Null)))
}

/// Refuse a request of a browser (`Origin` or `Sec-Fetch-Site` is there) to a host name that is not surely this server's own. A program
/// sends neither header and may use any name.
fn at_own_host(headers: &HeaderMap, public_url: &str) -> Result<(), ApiError> {
    let browser = headers.contains_key(header::ORIGIN) || headers.contains_key("sec-fetch-site");
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok());
    if !browser || is_own_host(host.unwrap_or(""), public_url) {
        return Ok(());
    }
    Err(ApiError::ForbiddenBecause(
        "The first set-up is not open at this host name. Open it at localhost or at the IP address of the server, or set HEADLA_PUBLIC_URL \
         to the address you use and start Headla again."
            .into(),
    ))
}
