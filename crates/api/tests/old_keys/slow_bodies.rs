//! The body of a write that is read for old keys before the router sees the request (issues #1487, #1570, #1591 and #1647): one that
//! stands still, one that is too large, one that breaks off and one that nobody may send any more.

use super::{common, renamed};
use axum::body::{Body, Bytes};
use axum::http::HeaderMap;
use headla_api::http::middleware::MAX_BODY_BYTES;
use headla_api::{AppState, Edge};
use headla_core::{AllowedOrigins, ApiLimits};
use headla_services::ApiLimiter;
use headla_testkit::http::request;
use headla_testkit::with_env;
use http_body_util::{BodyExt, Full};
use serde_json::json;
use std::future::{pending, ready, Future};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The one website whose pages may read the answers of [`impatient`].
const SHOP: &str = "https://www.example.com";

/// A server that waits `pause` for the next bytes of a body, with the old keys of [`renamed`]; and an administrator's token.
async fn impatient(env: &headla_testkit::Env, pause: Duration) -> (AppState, axum::Router, String) {
    let services = Arc::new(env.offline_services());
    let mut edge = Edge::standard(&services);
    edge.read_limits.body_pause = pause;
    edge.origins = Arc::new(AllowedOrigins::parse(SHOP).unwrap());
    let state = AppState { services, edge };
    let app = headla_api::router(state.clone(), axum::Router::new());
    let t = renamed(&app).await;
    (state, app, t)
}

/// A write with the old key of a collection, from a page of [`SHOP`].
fn write(token: &str, body: Body) -> axum::extract::Request {
    write_to("/items/articles", token, body)
}

/// A write to `uri`, from a page of [`SHOP`].
fn write_to(uri: &str, token: &str, body: Body) -> axum::extract::Request {
    let mut req = request("POST", uri, Some(token), "{}");
    req.headers_mut().insert("origin", SHOP.parse().unwrap());
    *req.body_mut() = body;
    req
}

type End = Option<Result<HeaderMap, std::io::Error>>;

/// The first half of a body, and then `end`.
fn half(end: impl Future<Output = End> + Send + 'static) -> Body {
    let sent = Full::new(Bytes::from_static(b"{\"title\": \"ha"));
    Body::new(sent.map_err(|never| match never {}).with_trailers(end))
}

/// A body that stops half way.
fn stalled() -> Body {
    half(pending())
}

/// A body whose client goes away half way.
fn broken_off() -> Body {
    let gone = std::io::Error::from(std::io::ErrorKind::ConnectionReset);
    half(ready(Some(Err(gone))))
}

/// A body of one byte more than the server takes.
fn too_large() -> Body {
    Body::from(vec![b' '; MAX_BODY_BYTES + 1])
}

/// The whole body of a new item.
fn whole() -> Body {
    Body::from(r#"{"title": "Whole"}"#)
}

/// A body that notes in `asked` that somebody read it.
fn noted(asked: Arc<AtomicBool>) -> Body {
    half(async move {
        asked.store(true, Ordering::SeqCst);
        None
    })
}

/// Issues #1570, #1591 and #1647: each write counts once, and one over the limit is refused before its body is read. Closest test: the one below, whose server has the usual rate limit; this one needs a limit that two requests use up.
#[tokio::test]
async fn a_body_read_for_old_keys_counts_for_the_rate_limit_before_it_is_read() {
    with_env(true, |env| async move {
        let (AppState { services, mut edge }, _, t) =
            impatient(&env, Duration::from_millis(200)).await;
        let limits = ApiLimits {
            writes_per_minute: 2,
            ..ApiLimits::default()
        };
        type Sent = fn() -> Body;
        let sent: [(Sent, u16); 4] = [
            (stalled, 408),
            (too_large, 413),
            (broken_off, 400),
            (whole, 200),
        ];
        for (minute, (body, status)) in (1..).zip(sent) {
            // A clock that stands still: the count cannot start again in the middle of the test. Each body has a minute of its own.
            let cache = services.ctx.cache.clone();
            let clock = Arc::new(move || minute * 1_000);
            edge.limiter = Arc::new(ApiLimiter::with_clock(cache, limits, clock));
            let (services, edge) = (services.clone(), edge.clone());
            let app = headla_api::router(AppState { services, edge }, axum::Router::new());
            let mut answers = Vec::new();
            for _ in 0..2 {
                answers.push(common::call(&app, write(&t, body())).await.0);
            }
            let asked = Arc::new(AtomicBool::default());
            let over = write(&t, noted(asked.clone()));
            answers.push(common::call(&app, over).await.0);
            assert_eq!(answers, [status, status, 429]);
            assert!(!asked.load(Ordering::SeqCst), "{status}: the body was read");
        }
    })
    .await;
}

/// Issues #1487 and #1591: the body of a write that may name an old key is read before the router sees the request. One that is refused
/// there gets a problem with the headers of every answer, which the page of a listed website can read. Closest test:
/// `the_old_keys_of_a_body_are_read_in_a_write_of_items_only` in `old_keys.rs`; it has the limits of a real server (30 seconds), and this one needs
/// a short one.
#[tokio::test]
async fn a_body_read_for_old_keys_may_not_stand_still_and_may_not_be_too_large() {
    with_env(true, |env| async move {
        let (_, app, t) = impatient(&env, Duration::from_secs(1)).await;
        for (body, status, code, path) in [
            (stalled(), 408, "BODY_TOO_SLOW", "/items/articles"),
            (too_large(), 413, "BODY_TOO_LARGE", "/items/articles"),
            // A client that goes away sent no body that is too large: it gets the answer of the route.
            (broken_off(), 400, "INVALID_BODY", "/items/posts"),
        ] {
            let a = common::exchange(&app, write(&t, body)).await;
            let problem = &a.body;
            assert_eq!((a.status, &problem["code"]), (status, &json!(code)));
            assert_eq!(problem["instance"], path, "{problem}");
            // The half that arrived is not taken for a request without a body.
            assert_ne!(problem["detail"], "A JSON body is required.", "{code}");
            assert_eq!(a.all("content-type"), ["application/problem+json"]);
            assert_eq!(a.all("x-content-type-options"), ["nosniff"], "{code}");
            assert_eq!(a.all("x-request-id").len(), 1, "{code}");
            assert_eq!(a.all("access-control-allow-origin"), [SHOP], "{code}");
            let vary = a.all("vary").join(",");
            assert!(vary.contains("origin"), "{code}: {vary}");
        }
        let (_, counts) = common::send(&app, "GET", "/server/security-events", Some(&t), "").await;
        assert!(
            counts["data"]["slow_client"].as_u64() >= Some(1),
            "{counts}"
        );
        // A body that is not JSON can name no old key: only the route reads it, with the same answer to one that is too large.
        let mut other = write(&t, too_large());
        let plain = "text/plain".parse().unwrap();
        other.headers_mut().insert("content-type", plain);
        let (st, refused) = common::call(&app, other).await;
        assert_eq!((st, &refused["code"]), (413, &json!("BODY_TOO_LARGE")));
        // So does a route that never looks for old keys (issue #1647).
        for (body, status, code) in [
            (too_large(), 413, "BODY_TOO_LARGE"),
            (broken_off(), 400, "INVALID_BODY"),
        ] {
            let (st, refused) = common::call(&app, write_to("/roles", &t, body)).await;
            assert_eq!((st, &refused["code"]), (status, &json!(code)));
        }
    })
    .await;
}
