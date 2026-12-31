//! The security headers of every API answer, and the last-resort handler for a panic.
//!
//! Headers (OWASP REST Security Cheat Sheet, "Security Headers"; OWASP HTTP Headers Cheat Sheet;
//! ASVS 5.0.0 V14.3.2, V3.4.4): `Cache-Control: no-store` so no cache keeps what a person was
//! sent, `X-Content-Type-Options: nosniff`, a Content-Security-Policy that allows nothing and no
//! framing, `Referrer-Policy: no-referrer` and `X-Frame-Options: DENY` (still advised for older
//! browsers). A route that sets one of them itself keeps its own value. Not set here:
//! `Strict-Transport-Security` (`hsts.rs`: only over a secure connection) and `Permissions-Policy`,
//! which only matters for pages. The admin's own pages have their own, stricter set (`crates/server/src/web.rs`).
//!
//! The panic handler (ASVS 5.0.0 V16.5.4): a panic in a handler becomes the usual
//! `500 INTERNAL_ERROR` problem. Its message goes to the log under the request's
//! reference, the client sees only the reference, and the server keeps running.

use crate::http::error::ApiError;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{header, HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use headla_core::ApiError as CoreError;
use std::any::Any;

/// The Content-Security-Policy of an API answer: nothing may load, nothing may frame it.
pub const CSP: &str = "default-src 'none'; frame-ancestors 'none'";

const HEADERS: [(HeaderName, &str); 5] = [
    (header::CACHE_CONTROL, "no-store"),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::CONTENT_SECURITY_POLICY, CSP),
    (header::REFERRER_POLICY, "no-referrer"),
    (header::X_FRAME_OPTIONS, "DENY"),
];

/// Add the headers to the answer unless the route set them.
pub async fn security_headers(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    for (name, value) in HEADERS {
        if !headers.contains_key(&name) {
            headers.insert(name, HeaderValue::from_static(value));
        }
    }
    response
}

/// The answer to a request whose handler panicked.
pub fn panic_response(panic: Box<dyn Any + Send + 'static>) -> Response<Body> {
    let what = panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic that is not text".to_string());
    ApiError(CoreError::internal(format!(
        "a request handler panicked: {what}"
    )))
    .into_response()
}

#[cfg(test)]
mod tests {
    use crate::http::middleware::api_layers;
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use axum::routing::get;
    use axum::Router;
    use headla_core::AllowedOrigins;
    use tower::ServiceExt;

    async fn boom() -> &'static str {
        panic!("secret detail from 10.0.0.1: index out of range")
    }

    async fn fine() -> &'static str {
        "fine"
    }

    async fn get_path(app: &Router, path: &str) -> axum::response::Response {
        let req = Request::builder().uri(path).body(Body::empty());
        let Ok(req) = req else { panic!("bad request") };
        match app.clone().oneshot(req).await {
            Ok(r) => r,
            Err(never) => match never {},
        }
    }

    #[tokio::test]
    async fn a_panic_becomes_a_500_problem_with_a_reference_and_the_server_goes_on() {
        let app = api_layers(
            Router::<()>::new()
                .route("/boom", get(boom))
                .route("/ok", get(fine)),
            &AllowedOrigins::Every,
        );
        let r = get_path(&app, "/boom").await;
        assert_eq!(r.status(), 500);
        let header = |n: &str| {
            r.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string()
        };
        assert_eq!(header("content-type"), "application/problem+json");
        let reference = header("x-request-id");
        assert!(!reference.is_empty());
        // The answer still has the security headers.
        assert_eq!(header("cache-control"), "no-store");
        let bytes = to_bytes(r.into_body(), 4096).await.unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).to_string();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(v["code"], "INTERNAL_ERROR");
        assert_eq!(v["status"], 500);
        assert_eq!(v["reference"], reference.as_str());
        assert_eq!(v["instance"], "/boom");
        assert!(text.contains(&reference));
        assert!(
            !text.contains("secret detail")
                && !text.contains("10.0.0.1")
                && !text.contains("panicked"),
            "{text}"
        );
        // The next request works.
        let next = get_path(&app, "/ok").await;
        assert_eq!(next.status(), 200);
    }

    #[tokio::test]
    async fn a_route_that_sets_its_own_cache_control_keeps_it() {
        async fn cached() -> ([(&'static str, &'static str); 1], &'static str) {
            ([("cache-control", "private, max-age=5")], "x")
        }
        let app = api_layers(
            Router::<()>::new().route("/c", get(cached)),
            &AllowedOrigins::Every,
        );
        let r = get_path(&app, "/c").await;
        let cc = r
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok());
        assert_eq!(cc, Some("private, max-age=5"));
        assert!(r.headers().get("x-content-type-options").is_some());
    }
}
