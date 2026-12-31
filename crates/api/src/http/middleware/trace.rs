//! The span that every log line of a request stands in. It is written at `debug` only (`RUST_LOG=debug` or `tower_http=debug`), and what it
//! takes from the request has a largest length there too, like everything else in the log (issue #1893).

use axum::extract::Request;
use headla_core::log::safe;
use tracing::Span;

/// The span of `req`: its method, its path and its HTTP version. The query is left out, because it may hold a token or a value somebody
/// typed. The target is the one that tower-http gives its own span, so a filter of `tower_http` switches it on and off with its lines.
pub(super) fn request_span(req: &Request) -> Span {
    tracing::debug_span!(
        target: "tower_http::trace::make_span",
        "request",
        method = %safe(req.method().as_str()),
        path = %safe(req.uri().path()),
        version = ?req.version(),
    )
}
