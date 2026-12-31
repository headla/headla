//! Tests of the refusal of a body that stands still: only a reader that met the limit changes the answer. The closest tests are in
//! `crates/server/tests/slow_clients.rs`, which send the pieces over a socket; the merge gate runs only the tests of the crate a
//! mutant is in, so the layer needs its own here.

use super::*;
use axum::body::{to_bytes, Bytes};
use axum::http::HeaderMap;
use axum::routing::post;
use axum::Router;
use http_body_util::Full;
use std::future::{pending, ready, Future};
use tower::ServiceExt;

const LIMIT: Duration = Duration::from_millis(50);

type End = Option<Result<HeaderMap, std::io::Error>>;

/// What a handler that reads the body answers to a body of four bytes that ends as `end` says: the status, the `Connection` header
/// and the text.
async fn answer(end: impl Future<Output = End> + Send + 'static) -> (u16, Option<String>, String) {
    let app = Router::new()
        .route("/", post(|body: Bytes| async move { body }))
        .layer(axum::middleware::from_fn(refuse_slow_body));
    let sent = Full::new(Bytes::from_static(b"half"))
        .map_err(|never| match never {})
        .with_trailers(end);
    let req = Request::post("/").body(Body::new(sent)).unwrap();
    let answered = app.oneshot(limit_pauses(req, LIMIT));
    let resp = tokio::time::timeout(Duration::from_secs(20), answered)
        .await
        .expect("the body is waited for without a limit")
        .unwrap();
    let close = resp.headers().get(header::CONNECTION);
    let close = close.map(|v| v.to_str().unwrap().to_string());
    let status = resp.status().as_u16();
    let text = to_bytes(resp.into_body(), 4096).await.unwrap();
    (status, close, String::from_utf8_lossy(&text).into_owned())
}

#[tokio::test]
async fn a_body_that_stands_still_is_a_408_that_ends_the_connection() {
    let (status, close, text) = answer(pending()).await;
    assert_eq!((status, close.as_deref()), (408, Some("close")), "{text}");
    assert!(text.contains("BODY_TOO_SLOW"), "{text}");
}

#[tokio::test]
async fn a_body_that_ends_or_breaks_off_keeps_the_answer_of_its_reader() {
    assert_eq!(answer(ready(None)).await, (200, None, "half".into()));
    // The client went away in the middle: that is no slow client.
    let gone = std::io::Error::from(std::io::ErrorKind::ConnectionReset);
    let (status, close, text) = answer(ready(Some(Err(gone)))).await;
    assert_eq!((status, close), (400, None), "{text}");
}
