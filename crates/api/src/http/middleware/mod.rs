//! Tower middleware for the API routes: tracing, request ids, CORS, security headers, the
//! `Deprecation` and `Sunset` headers of deprecated routes, the last-resort panic handler,
//! the refusal of a body that stands still or is too large, `Strict-Transport-Security` over secure connections, the way of a browser from `/` to the admin, the first-run gate, the rate limit and the
//! body-size limit; plus trailing-slash handling for the whole server.

mod alias;
mod cors;
mod deprecation;
mod events;
mod gate;
mod headers;
mod hsts;
mod landing;
mod limit;
mod open;
mod repeated;
mod request_id;
mod slow_body;
mod trace;
mod visitors;

pub use alias::refuse_unread;
pub use deprecation::{announce, deprecation_headers};
pub use events::{counts, headers_too_slow, security_events, Actor, Kind, TARGET};
pub use gate::{open_during_setup, require_setup};
pub use headers::{panic_response, security_headers, CSP};
pub use hsts::{strict_transport_security, HSTS};
pub use landing::landing;
pub use limit::{rate_limit, UNCOUNTED};
pub use open::admit;
pub use repeated::given_once;
pub use slow_body::{limit_pauses, refuse_slow_body, Stalled};
pub use visitors::{unknown_is_a_visitor, whose};

use crate::http::error::Cause;
use crate::http::problem::Problem;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{header, Uri};
use axum::middleware::Next;
use axum::response::Response;
use axum::Router;
use headla_core::{log, AllowedOrigins};
use request_id::REQUEST_ID;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;

/// Largest request body accepted (10 MiB), of a caller who is signed in; `crate::http::holds` has the others.
pub const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;
/// The longest address (path and query) of a request that is read, in bytes.
pub const MAX_ADDRESS_BYTES: usize = 32 * 1024;
/// How much of the cause of a server error goes to the log: the database may repeat a value that was sent.
const CAUSE_TEXT: usize = 2_000;

/// An error answer gets the path of the request as its `instance` (RFC 9457), and its title and fixed message in the
/// language the request asks for (`Accept-Language`, issue #239).
///
/// A server error also gets the request's reference, in `detail` and `reference`,
/// and its real cause goes to the log under the same reference. Nothing else
/// about it is sent.
pub async fn add_instance(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let language = crate::http::extract::language_of(req.headers());
    let reference = req
        .headers()
        .get(REQUEST_ID)
        .and_then(|v| v.to_str().ok())
        .map(String::from);
    let response = next.run(req).await;
    let Some(mut problem) = response.extensions().get::<Problem>().cloned() else {
        return response;
    };
    problem.localize(language);
    if problem.status == 500 {
        let cause = response
            .extensions()
            .get::<Cause>()
            .map(|c| log::safe_to(&c.0, CAUSE_TEXT));
        tracing::error!(request = ?reference, cause = cause.as_deref(), "server error");
        if let Some(r) = reference {
            let args = [
                ("detail", problem.detail.as_str()),
                ("reference", r.as_str()),
            ];
            problem.detail = headla_core::i18n::text(language, "problem-reference", &args)
                .unwrap_or_else(|| format!("{} Reference: {r}.", problem.detail));
            problem.reference = Some(r);
        }
    }
    let (mut parts, _) = response.into_parts();
    // The body changes, so the old length no longer holds.
    parts.headers.remove(header::CONTENT_LENGTH);
    let body = problem.to_value(Some(&path)).to_string();
    Response::from_parts(parts, Body::from(body))
}

/// Wrap a route group with the API layers (outermost first: request id, trace, security headers,
/// the headers of deprecated routes, CORS, body limit, the problem's `instance`;
/// innermost: the panic handler, so a panic becomes a problem that still gets its `instance` and reference). Pages of
/// `origins` may read the answers in a browser.
pub fn api_layers<S: Clone + Send + Sync + 'static>(
    router: Router<S>,
    origins: &AllowedOrigins,
) -> Router<S> {
    router
        .layer(CatchPanicLayer::custom(
            panic_response as fn(Box<dyn std::any::Any + Send>) -> axum::response::Response,
        ))
        .layer(axum::middleware::from_fn(add_instance))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(cors::cors(origins))
        .layer(axum::middleware::from_fn(cors::own_pages_only))
        .layer(axum::middleware::from_fn(deprecation_headers))
        .layer(axum::middleware::from_fn(security_headers))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(trace::request_span as fn(&Request) -> tracing::Span),
        )
        .layer(PropagateRequestIdLayer::new(REQUEST_ID))
        .layer(SetRequestIdLayer::new(REQUEST_ID, MakeRequestUuid))
        .layer(axum::middleware::map_request(request_id::drop_unfit))
}

/// `/items/articles/` is the same as `/items/articles` (the admin's `/admin/` is left alone).
pub fn trim_trailing_slash(mut req: Request) -> Request {
    let path = req.uri().path();
    if path.len() > 1 && path.ends_with('/') && !path.starts_with("/admin") {
        let trimmed = path.trim_end_matches('/');
        let rebuilt = match req.uri().query() {
            Some(q) => format!("{trimmed}?{q}"),
            None => trimmed.to_string(),
        };
        if let Ok(uri) = rebuilt.parse::<Uri>() {
            *req.uri_mut() = uri;
        }
    }
    req
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::error::ApiError;
    use axum::body::to_bytes;
    use axum::routing::get;
    use headla_core::ApiError as CoreError;
    use tower::ServiceExt;

    async fn fails() -> Result<&'static str, ApiError> {
        Err(ApiError(CoreError::not_unique("The slug is taken.")))
    }

    #[tokio::test]
    async fn an_error_answer_names_the_request_path_as_its_instance() {
        let app = Router::new()
            .route("/items/articles", get(fails))
            .layer(axum::middleware::from_fn(add_instance));
        let req = Request::builder()
            .uri("/items/articles?x=1")
            .body(Body::empty());
        let Ok(req) = req else { return };
        let resp = match app.oneshot(req).await {
            Ok(r) => r,
            Err(never) => match never {},
        };
        assert_eq!(resp.status(), 409);
        let content = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        assert_eq!(content.as_deref(), Some("application/problem+json"));
        let bytes = to_bytes(resp.into_body(), 4096).await.unwrap_or_default();
        let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        assert_eq!(
            v["instance"], "/items/articles",
            "the path, without the query"
        );
        assert_eq!(v["code"], "DUPLICATE_VALUE");
    }

    async fn refused() -> Result<&'static str, ApiError> {
        Err(ApiError(CoreError::invalid_credentials()))
    }

    async fn broken() -> Result<&'static str, ApiError> {
        Err(ApiError(CoreError::internal("SELECT failed")))
    }

    /// The answer of `path` (served by the two handlers above) to a request with `Accept-Language: language`.
    async fn answer_in(path: &str, language: &str) -> serde_json::Value {
        let app = Router::new()
            .route("/auth/login", get(refused))
            .route("/boom", get(broken))
            .route("/items/articles", get(fails))
            .layer(axum::middleware::from_fn(add_instance));
        let req = Request::builder()
            .uri(path)
            .header("accept-language", language)
            .header("x-request-id", "r-239")
            .body(Body::empty());
        let Ok(req) = req else {
            return serde_json::Value::Null;
        };
        let resp = match app.oneshot(req).await {
            Ok(r) => r,
            Err(never) => match never {},
        };
        let bytes = to_bytes(resp.into_body(), 4096).await.unwrap_or_default();
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    /// Issue #239. Closest test: `an_error_answer_names_the_request_path_as_its_instance`, which reads one answer with no
    /// language; this one sends `Accept-Language` and reads three answers, so it has its own routes.
    #[tokio::test]
    async fn an_error_answer_is_written_in_the_language_of_the_request() {
        let arabic = answer_in("/auth/login", "ar-EG,ar;q=0.9").await;
        assert_eq!(arabic["title"], "بيانات الدخول غير صالحة");
        assert_eq!(
            arabic["detail"],
            "البريد الإلكتروني أو كلمة المرور غير صحيحة."
        );
        assert_eq!(
            arabic["code"], "INVALID_CREDENTIALS",
            "the code clients match on stays"
        );
        let english = answer_in("/auth/login", "fr").await;
        assert_eq!(english["detail"], "Incorrect email or password.");
        let own = answer_in("/items/articles", "ar").await;
        assert_eq!(own["title"], "قيمة مكررة");
        assert_eq!(
            own["detail"], "The slug is taken.",
            "a message built from names stays English"
        );
        let inside = answer_in("/boom", "ar").await;
        assert_eq!(inside["detail"], "خطأ داخلي في الخادم. المرجع: r-239.");
        assert_eq!(inside["reference"], "r-239");
    }

    /// Closest test: `an_error_answer_names_the_request_path_as_its_instance`, which sends no body and has one layer; the largest body is a
    /// layer of `api_layers`.
    #[tokio::test]
    async fn a_body_of_ten_mebibytes_is_read_and_a_larger_one_is_refused() {
        async fn size(body: axum::body::Bytes) -> String {
            body.len().to_string()
        }
        let answer = |size_sent: usize| async move {
            let app = Router::<()>::new().route("/", axum::routing::post(size));
            let app = api_layers(app, &AllowedOrigins::Every);
            let req = Request::post("/").body(Body::from(vec![b'x'; size_sent]));
            let answer = app.oneshot(req.unwrap()).await.unwrap();
            answer.status().as_u16()
        };
        assert_eq!(answer(10_485_760).await, 200);
        assert_eq!(answer(10_485_761).await, 413);
    }
}
