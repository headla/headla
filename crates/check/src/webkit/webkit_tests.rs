//! What the self-test says when WebKit stops answering (issue #390): a server in the place of the driver, no browser.
//!
//! The closest tests are those of `steps/auth/webkit_session_tests.rs`; they cannot be extended, because they judge cookies that
//! a working WebKit gave, and the one that starts WebKit cannot make it hang or crash.

use super::*;

/// A session whose driver is whatever listens on `port`.
fn session(name: &str, port: u16) -> WebKit {
    WebKit {
        driver: start::tests::standing_in(name, "sleep 60", port).0,
        session: "one".into(),
        base: "http://127.0.0.1:1".into(),
        answer: Duration::from_millis(500),
        appear: Duration::from_millis(500),
    }
}

#[tokio::test]
async fn a_command_that_is_never_answered_ends_and_is_named() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let w = session("mute", silent.local_addr().unwrap().port());
    let said = tokio::time::timeout(Duration::from_secs(10), w.reload()).await;
    let said = said.expect("the command has no time limit").unwrap_err();
    assert!(said.contains("POST /refresh"), "{said}");
    assert!(said.contains("did not answer within"), "{said}");
}

#[tokio::test]
async fn a_wait_that_fails_says_what_the_driver_said_last() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let crashed = json!({"value": {"error": "invalid session id", "message": "the page crashed"}});
    let app = axum::Router::new()
        .fallback(move || async move { (axum::http::StatusCode::NOT_FOUND, axum::Json(crashed)) });
    let server = tokio::spawn(async move { axum::serve(listener, app).await });
    let w = session("crashed", port);
    let said = w.wait("#header").await.unwrap_err();
    assert!(said.contains("#header did not appear"), "{said}");
    assert!(said.contains("the page crashed"), "{said}");
    server.abort();
}

#[tokio::test]
async fn a_driver_that_is_gone_is_named_as_the_cause() {
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let said = session("gone", port).wait("#header").await.unwrap_err();
    assert!(said.contains("no connection to WebKitWebDriver"), "{said}");
}
