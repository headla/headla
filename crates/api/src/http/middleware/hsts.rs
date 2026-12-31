//! `Strict-Transport-Security` (RFC 6797), on every answer, API and admin, that went out over a
//! secure connection and only then: "An HSTS Host MUST NOT include the STS header field in HTTP
//! responses conveyed over non-secure transport" (section 7.1), because a browser ignores it there
//! and a plain-HTTP answer that carries it says nothing true.
//!
//! A connection is secure when this server ends TLS itself (`HEADLA_TLS_CERT`, so every
//! connection is TLS), or when it comes from a reverse proxy listed in `HEADLA_TRUSTED_PROXIES`
//! that says the client used HTTPS (`X-Forwarded-Proto: https`, or `Forwarded: proto=https` when
//! `HEADLA_PROXY_HEADER` names that one). A client cannot fake it: from any other peer those headers are ignored.
//!
//! The value is one year with `includeSubDomains` (OWASP HTTP Strict Transport Security Cheat
//! Sheet); there is no `preload`, which is a decision for the site's owner.

use crate::http::state::AppState;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;

/// One year, as OWASP advises, for every subdomain.
pub const HSTS: &str = "max-age=31536000; includeSubDomains";

/// Did this request arrive over a secure connection?
fn secure(req: &Request, state: &AppState) -> bool {
    if state.edge.tls {
        return true;
    }
    let reported = state.edge.reported(req.headers(), req.extensions());
    reported.is_some_and(|r| r.https)
}

/// Add the header to the answer of a request that came over a secure connection.
pub async fn strict_transport_security(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let secure = secure(&req, &state);
    let mut response = next.run(req).await;
    if secure {
        response.headers_mut().insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static(HSTS),
        );
    }
    response
}
