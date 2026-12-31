//! Which id a request has: the client's when it has the form of one, else one of Headla's (issue #1860).
//!
//! The closest test is `a_panic_becomes_a_500_problem_with_a_reference_and_the_server_keeps_running` in `headers.rs`, which sends no id and
//! reads the one in a problem; here the ids that a client sends are compared with the one the handler and the answer get.

use crate::http::middleware::api_layers;
use axum::body::{to_bytes, Body};
use axum::http::{HeaderMap, Request};
use axum::routing::get;
use axum::Router;
use headla_core::AllowedOrigins;
use tower::ServiceExt;

/// The id that the handler found, as the extractors read it.
async fn seen(headers: HeaderMap) -> String {
    let id = headers.get("x-request-id").and_then(|v| v.to_str().ok());
    id.unwrap_or("").to_string()
}

/// The id of a request that brings the headers `sent`: what the handler found, which is also the one id of the answer.
async fn id_of(sent: &[&[u8]]) -> String {
    let app = api_layers(
        Router::<()>::new().route("/", get(seen)),
        &AllowedOrigins::Every,
    );
    let mut req = Request::builder().uri("/");
    for id in sent {
        req = req.header("x-request-id", *id);
    }
    let answer = app.oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let given = answer.headers().get_all("x-request-id").iter();
    let given: Vec<String> = given.map(|v| v.to_str().unwrap().to_string()).collect();
    let found = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    let found = String::from_utf8(found.to_vec()).unwrap();
    assert_eq!(given, [found.as_str()], "the answer carries the one used");
    found
}

#[tokio::test]
async fn an_id_of_the_client_is_kept_only_when_it_has_the_form_of_one() {
    let longest = "x".repeat(64);
    for good in ["a", "Order_7.retry-2", longest.as_str()] {
        assert_eq!(id_of(&[good.as_bytes()]).await, good);
    }
    let (over, huge) = ("x".repeat(65), "x".repeat(100 * 1024));
    let bad: [&[&[u8]]; 9] = [
        &[],
        &[b""],
        &[over.as_bytes()],
        &[huge.as_bytes()],
        &[b"two words"],
        &[b"a\tb"],
        &[b"a/b"],
        &["\u{e9}".as_bytes()],
        &[b"one", b"two"],
    ];
    for sent in bad {
        let own = id_of(sent).await;
        assert_eq!(own.len(), 36, "{own}");
        assert_eq!(own.matches('-').count(), 4, "{own}");
        assert_ne!(own, id_of(sent).await, "each request has its own");
    }
}
