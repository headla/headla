//! The request and the answer of the API tests. A new test file: the closest tests are the `call` helpers of
//! `crates/server/tests/http.rs` and `crates/api/tests/abilities.rs`, which this module replaces; they only run through a
//! whole router with a database, so the headers of the request itself are checked here.

use super::*;
use axum::response::IntoResponse;

#[test]
fn a_request_carries_the_token_and_a_json_type_only_with_a_body() {
    let req = request("POST", "/auth/login", Some("t0k"), "{\"a\":1}");
    assert_eq!(
        (req.method().as_str(), req.uri().path()),
        ("POST", "/auth/login")
    );
    let header = |r: &Request<Body>, n: &str| {
        r.headers()
            .get(n)
            .and_then(|v| v.to_str().ok())
            .map(String::from)
    };
    assert_eq!(header(&req, "authorization").as_deref(), Some("Bearer t0k"));
    assert_eq!(
        header(&req, "content-type").as_deref(),
        Some("application/json")
    );
    let bare = request("GET", "/items/articles?limit=1", None, "");
    assert_eq!(bare.uri().query(), Some("limit=1"));
    assert_eq!(
        (
            header(&bare, "authorization"),
            header(&bare, "content-type")
        ),
        (None, None)
    );
}

#[tokio::test]
async fn an_answer_is_its_status_its_type_and_its_json_body() {
    let made = (
        axum::http::StatusCode::CREATED,
        axum::Json(serde_json::json!({"data": 1})),
    )
        .into_response();
    let (status, kind, body) = answer(made).await;
    assert_eq!(
        (status, kind.as_str(), body),
        (201, "application/json", serde_json::json!({"data": 1}))
    );
    let (status, _, body) = answer((axum::http::StatusCode::NO_CONTENT, "").into_response()).await;
    assert_eq!((status, body), (204, Value::Null));
}

// Issue #625: the helpers panic on input they cannot use. The closest test is
// `a_request_carries_the_token_and_a_json_type_only_with_a_body`; it checks requests that succeed, so a
// `#[should_panic]` case cannot join it without hiding its own assertions.

#[test]
#[should_panic(expected = "GE T /items")]
fn a_method_that_cannot_be_read_panics() {
    let _ = request("GE T", "/items", None, "");
}

#[test]
#[should_panic(expected = "GET /a b")]
fn an_address_that_cannot_be_read_panics() {
    let _ = request("GET", "/a b", None, "");
}

#[test]
#[should_panic(expected = "token is no header value")]
fn a_token_that_is_no_header_value_panics() {
    let _ = request("GET", "/users/me", Some("t0k\nX-Other: 1"), "");
}

#[tokio::test]
#[should_panic(expected = "response body")]
async fn a_body_that_cannot_be_read_panics() {
    let broken = futures::stream::once(async {
        Err::<axum::body::Bytes, std::io::Error>(std::io::Error::other("connection reset"))
    });
    let resp = axum::response::Response::new(Body::from_stream(broken));
    let _ = answer(resp).await;
}

// The closest test is `a_request_carries_the_token_and_a_json_type_only_with_a_body`; it checks the request, these two check
// the readers of an answer and of a query value (issue #530).
#[test]
fn the_headers_of_an_answer_are_read_as_pairs_and_a_value_that_is_not_text_as_empty() {
    let mut headers = axum::http::HeaderMap::new();
    headers.insert("x-one", HeaderValue::from_static("1"));
    headers.insert("x-bytes", HeaderValue::from_bytes(b"caf\xe9").unwrap());
    let mut pairs = header_pairs(&headers);
    pairs.sort();
    assert_eq!(
        pairs,
        vec![
            ("x-bytes".to_string(), String::new()),
            ("x-one".to_string(), "1".to_string())
        ]
    );
}

#[test]
fn a_query_value_keeps_letters_and_digits_and_writes_every_other_byte_as_percent_hex() {
    assert_eq!(query_value("abc 12"), "abc%2012");
    assert_eq!(query_value("\"a b\""), "%22a%20b%22");
    assert_eq!(query_value("é"), "%C3%A9");
}

#[test]
fn an_activity_log_is_read_as_action_collection_and_item_with_a_missing_part_empty() {
    let log = serde_json::json!([
        {"action": "create", "collection": "posts", "item": "posts"},
        {"action": "delete", "collection": "tags"}
    ]);
    assert_eq!(
        activity_lines(&log),
        vec!["create posts posts".to_string(), "delete tags ".to_string()]
    );
    assert!(activity_lines(&Value::Null).is_empty());
}
