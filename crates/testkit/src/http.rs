//! One request through a router in the API tests and its answer (issue #503: the tests of `headla-api` and `headla-server`
//! share these in place of a copy each).

// The answer checker against the OpenAPI document (issue #718).
#[path = "conform/mod.rs"]
pub mod conform;

use axum::body::Body;
use axum::http::header::{HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use axum::http::{Method, Request};
use serde_json::Value;

/// Every header of an answer as (lower-case name, value), with "" for a value that is not text (issue #530: the API tests and
/// the self-test's client read the headers of an answer with this one reader).
pub fn header_pairs(headers: &axum::http::HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(n, v)| (n.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
        .collect()
}

/// `text` as a value of a query string: every byte but an ASCII letter or digit written as `%XX` (issue #530: the search
/// tests and the self-test's search step write their words this way).
pub fn query_value(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The entries of an activity log (the `data` of `GET /activity`) as "action collection item" lines, for a test that looks
/// for a change (issue #530: the schema tests and the self-test's data model step read the log this way).
pub fn activity_lines(log: &Value) -> Vec<String> {
    let text = |e: &Value, key: &str| e[key].as_str().unwrap_or("").to_string();
    log.as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            format!(
                "{} {} {}",
                text(e, "action"),
                text(e, "collection"),
                text(e, "item")
            )
        })
        .collect()
}

/// A request: `method` on `uri` (path and query), as the bearer of `token` when there is one, with `body` as JSON when it
/// is not empty. A method, an address or a token that cannot be sent as written panics (issue #625): the helper never
/// sends a different request than the one the test asked for.
pub fn request(method: &str, uri: &str, token: Option<&str>, body: &str) -> Request<Body> {
    let mut req = Request::new(Body::from(body.to_string()));
    *req.method_mut() =
        Method::from_bytes(method.as_bytes()).unwrap_or_else(|e| panic!("{method} {uri}: {e}"));
    *req.uri_mut() = uri
        .parse()
        .unwrap_or_else(|e| panic!("{method} {uri}: {e}"));
    if let Some(t) = token {
        let value = HeaderValue::from_str(&format!("Bearer {t}"))
            .unwrap_or_else(|e| panic!("{method} {uri}: the token is no header value ({e})"));
        req.headers_mut().insert(AUTHORIZATION, value);
    }
    if !body.is_empty() {
        let json = HeaderValue::from_static("application/json");
        req.headers_mut().insert(CONTENT_TYPE, json);
    }
    req
}

/// The status, the content type and the JSON body of an answer. An empty body or one that is not JSON is `Null`, a valid
/// answer; a body that cannot be read panics.
pub async fn answer(resp: axum::response::Response) -> (u16, String, Value) {
    let (status, kind, bytes) = answer_bytes(resp).await;
    (
        status,
        kind,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// The status, the content type and the raw body bytes of an answer, for a test that must see every byte the server sent
/// (a scan for a leaked secret reads a body that is not JSON too; #829); a body that cannot be read panics.
pub async fn answer_bytes(resp: axum::response::Response) -> (u16, String, Vec<u8>) {
    let status = resp.status().as_u16();
    let kind = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .expect("response body");
    (status, kind, bytes.to_vec())
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod tests;

/// A listener on a free port of this machine and its address (`http://127.0.0.1:<port>`): where the fake servers of the testkit
/// (the sign-in provider, the S3-compatible store) listen.
pub async fn bind_here() -> Result<(tokio::net::TcpListener, String), String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    Ok((listener, format!("http://127.0.0.1:{port}")))
}

/// Serve `app` on `listener` until the task is aborted.
pub fn serve_on(
    listener: tokio::net::TcpListener,
    app: axum::Router,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    })
}
