//! The `Deprecation` and `Sunset` headers on every answer of a deprecated route (issue #272): one layer on the API routes,
//! driven by the table in `http::deprecated`, so no handler adds them itself. Success, error, `HEAD` and the answers the
//! outer layers make (rate limit, panic) all carry them, because the layer sees the finished answer.

use crate::http::deprecated::{find, Deprecation, DEPRECATED};
use axum::extract::{MatchedPath, Request};
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;

/// The layer over the real table.
pub async fn deprecation_headers(req: Request, next: Next) -> Response {
    announce(DEPRECATED, req, next).await
}

/// Add the headers of the row of `table` that covers the request, if any. The row is found by the route the router
/// matched (`MatchedPath`), so a request no route matches (the fallback) carries no headers.
pub async fn announce(table: &[Deprecation], req: Request, next: Next) -> Response {
    let route = req.extensions().get::<MatchedPath>();
    let row = route.and_then(|r| find(table, req.method(), r.as_str()).copied());
    let mut response = next.run(req).await;
    if let Some(row) = row {
        let headers = response.headers_mut();
        for (name, value) in [
            ("deprecation", row.deprecation_value()),
            ("sunset", row.sunset_value()),
        ] {
            if let Ok(v) = HeaderValue::from_str(&value) {
                headers.insert(HeaderName::from_static(name), v);
            }
        }
    }
    response
}

#[cfg(test)]
mod tests {
    // No earlier test sets up a deprecated route; the nearest, `middleware::headers` tests, run `api_layers` over the real
    // (empty) table, so they cannot show the headers on a row of a test table.
    use super::*;
    use crate::http::error::ApiError;
    use axum::body::Body;
    use axum::routing::get;
    use axum::Router;
    use headla_core::ApiError as CoreError;
    use tower::ServiceExt;

    const TABLE: &[Deprecation] = &[Deprecation {
        method: "GET",
        path: "/old/{id}",
        since: 1_767_225_600,
        sunset: 1_798_761_599,
    }];

    async fn found(
        axum::extract::Path(id): axum::extract::Path<String>,
    ) -> Result<&'static str, ApiError> {
        match id.as_str() {
            "gone" => Err(ApiError(CoreError::not_found("No such item."))),
            _ => Ok("old"),
        }
    }

    /// Nested like the real feature routes (`/users` nests `/{id}` beside `/me`), so the layer must see the full route.
    fn app() -> Router {
        let old = Router::new()
            .route("/{id}", get(found))
            .route("/me", get(|| async { "me" }));
        Router::new()
            .nest("/old", old)
            .route("/new/{id}", get(found))
            .layer(axum::middleware::from_fn(|req, next| {
                announce(TABLE, req, next)
            }))
    }

    /// The status and the two headers of an answer.
    async fn ask(method: &str, path: &str) -> (u16, Option<String>, Option<String>) {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty());
        let Ok(req) = req else { return (0, None, None) };
        let r = match app().oneshot(req).await {
            Ok(r) => r,
            Err(never) => match never {},
        };
        let h = |n: &str| {
            r.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .map(String::from)
        };
        (r.status().as_u16(), h("deprecation"), h("sunset"))
    }

    fn announced(status: u16) -> (u16, Option<String>, Option<String>) {
        let sunset = "Thu, 31 Dec 2026 23:59:59 GMT";
        (status, Some("@1767225600".into()), Some(sunset.into()))
    }

    #[tokio::test]
    async fn a_success_of_a_deprecated_route_carries_both_headers() {
        assert_eq!(ask("GET", "/old/7").await, announced(200));
    }

    #[tokio::test]
    async fn an_error_of_a_deprecated_route_carries_both_headers() {
        assert_eq!(ask("GET", "/old/gone").await, announced(404));
    }

    #[tokio::test]
    async fn a_head_of_a_deprecated_route_carries_both_headers() {
        assert_eq!(ask("HEAD", "/old/7").await, announced(200));
    }

    #[tokio::test]
    async fn another_route_carries_neither_header() {
        assert_eq!(ask("GET", "/new/7").await, (200, None, None));
        assert_eq!(ask("GET", "/new/gone").await, (404, None, None));
    }

    #[tokio::test]
    async fn a_static_route_beside_a_deprecated_parameter_route_carries_neither_header() {
        // `/old/me` fits the pattern `/old/{id}`, but axum routes it to its own handler: only that route's row counts.
        assert_eq!(ask("GET", "/old/me").await, (200, None, None));
        assert_eq!(ask("HEAD", "/old/me").await, (200, None, None));
    }

    #[tokio::test]
    async fn a_path_no_route_matches_carries_neither_header() {
        assert_eq!(ask("GET", "/old/7/more").await, (404, None, None));
    }
}
