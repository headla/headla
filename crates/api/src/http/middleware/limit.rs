//! The general rate limit as a layer: every API request is counted for its caller before any
//! work is done (OWASP ASVS 5.0.0 V2.4.1; the policy and the counting are in
//! [`headla_services::ApiLimiter`]). Preflight requests are answered by the CORS layer before
//! they get here. Only the liveness ping is not counted, so a probe can never be locked out.
//! `/auth/refresh` and `/auth/logout` count for the client address only, on the write counter,
//! never for a person (issue #627): they carry a refresh token, and guessing one must be limited
//! like a password. A request over the limit is refused here, before any token is read. Refresh
//! tokens these two paths do not know also lock the address (`AuthService::renewal_gate`).
//! Requests whose address is not known share one counter with half the limit. Signing in has its
//! own limits (`auth/limiter`).
//! A request whose path names a collection is counted a little earlier, before the old keys that still work are read (issue #1864): that costs
//! queries when Redis is away, reads the body of a write (issue #1647) and asks who sent the request (issue #1429). The layer then finds the
//! outcome with the request and does not count it again.

use crate::http::error::ApiError;
use crate::http::extract::bearer_token;
use crate::http::state::AppState;
use axum::extract::{Request, State};
use axum::http::{request::Parts, Method};
use axum::middleware::Next;
use axum::response::Response;
use headla_core::address_key;

/// The one path the general rate limit does not count: the liveness ping (the OpenAPI document describes no 429 for it).
pub const UNCOUNTED: &str = "/server/ping";

/// What counting a request said, kept in its extensions, so it is counted once.
#[derive(Clone)]
struct Counted(Result<(), headla_core::ApiError>);

/// Does the request carry a refresh token, to renew its session or to end it?
fn is_renewal(path: &str) -> bool {
    matches!(path, "/auth/refresh" | "/auth/logout")
}

/// Count the request, unless it is counted already: an error when it is over the limit.
pub(super) async fn count(
    state: &AppState,
    parts: &mut Parts,
) -> Result<(), headla_core::ApiError> {
    if let Some(Counted(said)) = parts.extensions.get::<Counted>() {
        return said.clone();
    }
    let renewal = is_renewal(parts.uri.path());
    let reads = matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS);
    let ip = state
        .edge
        .client_address(&parts.headers, &parts.extensions)
        .map(|ip| ip.to_string());
    let keys = if renewal {
        vec![address_key(ip.as_deref())]
    } else {
        let token = bearer_token(&parts.headers);
        state
            .services
            .auth
            .rate_keys(token.as_deref(), ip.as_deref())
    };
    let said = state.edge.limiter.check(&keys, renewal || !reads).await;
    parts.extensions.insert(Counted(said.clone()));
    said
}

pub async fn rate_limit(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if req.uri().path() == UNCOUNTED {
        return Ok(next.run(req).await);
    }
    let (mut parts, body) = req.into_parts();
    count(&state, &mut parts).await?;
    Ok(next.run(Request::from_parts(parts, body)).await)
}
