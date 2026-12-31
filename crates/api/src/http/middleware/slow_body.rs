//! A request body that stands still (issue #1487; OWASP ASVS 5.0.0 V15.2.2), or takes too long as a whole (issue #1859, `extract/whole.rs`). [`limit_pauses`] wraps the body before anything reads it,
//! so every reader (JSON, forms, the reading of old keys) stops waiting at the same limit. A reader only sees a body that broke off and
//! would answer that the body is wrong; [`refuse_slow_body`] puts `408 BODY_TOO_SLOW` in the place of that answer.

use crate::http::error::ApiError;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{header, Extensions, HeaderValue};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use headla_core::ApiError as CoreError;
use http_body_util::BodyExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tower_http::timeout::{TimeoutBody, TimeoutError};

/// Kept in the extensions of a request: did a reader of its body meet the limit?
#[derive(Debug, Clone, Default)]
pub struct Stalled(Arc<AtomicBool>);

impl Stalled {
    /// The body of the request with these extensions stood still for too long.
    pub fn is_in(extensions: &Extensions) -> bool {
        extensions
            .get::<Stalled>()
            .is_some_and(|s| s.0.load(Ordering::SeqCst))
    }

    /// The body of the request with these extensions took too long as a whole.
    pub(crate) fn note(extensions: &Extensions) {
        if let Some(stalled) = extensions.get::<Stalled>() {
            stalled.0.store(true, Ordering::SeqCst);
        }
    }
}

/// The request with a body whose reading fails when no byte arrives for `limit`. The time runs only while somebody waits for the next
/// bytes, so a server that is busy with those it has never counts against the client.
pub fn limit_pauses(mut req: Request, limit: Duration) -> Request {
    let stalled = Stalled::default();
    req.extensions_mut().insert(stalled.clone());
    req.map(|body| {
        Body::new(TimeoutBody::new(limit, body).map_err(move |e| {
            if e.is::<TimeoutError>() {
                stalled.0.store(true, Ordering::SeqCst);
            }
            e
        }))
    })
}

/// Answer `408` when the body of the request stood still or took too long, before the handler ran or while it read. The connection ends with the answer
/// (RFC 9110, section 15.5.9): the rest of the body would be read as the next request. The layer lies inside the
/// rate limit, so such a request is counted for its caller like any other (issue #1570).
pub async fn refuse_slow_body(req: Request, next: Next) -> Response {
    let extensions = req.extensions().clone();
    if !Stalled::is_in(&extensions) {
        let response = next.run(req).await;
        if !Stalled::is_in(&extensions) {
            return response;
        }
    }
    let mut refusal = ApiError(CoreError::BodyTooSlow).into_response();
    refusal
        .headers_mut()
        .insert(header::CONNECTION, HeaderValue::from_static("close"));
    refusal
}

#[cfg(test)]
#[path = "slow_body_tests.rs"]
mod tests;
