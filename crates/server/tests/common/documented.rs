//! Every JSON success answer a test reads through `send_via`, `uploads::raw`, `setup.rs`, `http.rs`, `problems.rs`,
//! `demo_mode.rs` or `http_hygiene.rs` fits the shape the OpenAPI document describes for its route and status (issues #718,
//! #829). Only `http_framing.rs`, `files_before_reading.rs` and `tls.rs` read raw socket bytes, and they read no success body. The check is `headla_testkit::http::conform::Documented`,
//! shared with the tests of `headla-api`, so each API test that reads an answer checks it once and a handler cannot change an
//! answer without its description changing too.

use headla_testkit::http::conform::Documented;
use headla_testkit::http::{answer, answer_bytes, request};
use serde_json::Value;
use tower::ServiceExt;
use utoipa::OpenApi;

/// The document of this crate's tests, built once per test binary.
pub static DOC: Documented =
    Documented::new(|| serde_json::to_value(headla_api::ApiDoc::openapi()).unwrap_or_default());

/// Fail the test when the success answer `body` of `method uri`, sent as `content_type`, is JSON and does not fit its
/// description.
pub fn check(method: &str, uri: &str, (status, content_type): (u16, &str), body: &Value) {
    DOC.check(method, uri, (status, content_type), body);
}

/// (status, content type, body) of one request through the whole app (`http.rs`, `problems.rs`), with `body` as JSON when it is
/// not empty; a success answer is checked against the document.
pub async fn call(
    services: super::Services,
    (method, uri): (&str, &str),
    token: Option<&str>,
    body: &str,
) -> (u16, String, Value) {
    let req = request(method, uri, token, body);
    let resp = headla::service(services).oneshot(req).await.unwrap();
    let (status, kind, v) = answer(resp).await;
    check(method, uri, (status, &kind), &v);
    (status, kind, v)
}

/// (status, raw body as text) of one request through the whole app (`demo_mode.rs`): the text is every byte the server sent,
/// JSON or not, so a scan for a secret sees a body the JSON reader would turn into `null`; a JSON success answer is still
/// checked against the document.
pub async fn call_text(
    services: super::Services,
    (method, uri): (&str, &str),
    token: Option<&str>,
    body: &str,
) -> (u16, String) {
    let req = request(method, uri, token, body);
    let resp = headla::service(services).oneshot(req).await.unwrap();
    let (status, kind, bytes) = answer_bytes(resp).await;
    let v = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    check(method, uri, (status, &kind), &v);
    (status, String::from_utf8_lossy(&bytes).into_owned())
}
