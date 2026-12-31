//! The open requests of one client address, and the room that the bodies of visitors share (issue #1859), through the router and without a socket: the
//! numbers are small ones, and the test decides when an answer is read and when a client goes away.
//!
//! Closest tests: those of `renewal.rs`, about how many requests an address may make in a minute. They cannot be extended: no request there is
//! open beside another one. `crates/server/tests/held_by_visitors.rs` has the same over a socket.

mod common;

use axum::body::{Body, Bytes};
use axum::extract::ConnectInfo;
use axum::http::Request;
use axum::response::Response;
use axum::routing::get;
use futures::stream;
use headla_api::http::holds::{Holds, SMALL};
use headla_api::{AppState, Edge};
use headla_services::Slots;
use headla_testkit::http::{answer, header_pairs};
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

const SHORT: Duration = Duration::from_millis(100);

/// A server that holds what `holds` says, with one file beside the API, as the web admin is.
fn app(env: &Env, holds: Holds) -> axum::Router {
    let services = Arc::new(env.offline_services());
    let edge = Edge {
        holds,
        ..Edge::standard(&services)
    };
    let admin = axum::Router::new().route("/admin/boot.js", get(|| async { "boot" }));
    headla_api::router(AppState { services, edge }, admin)
}

/// `method uri` from the address `peer`.
fn from(peer: &str, method: &str, uri: &str, body: Body) -> Request<Body> {
    let mut req = Request::builder().method(method).uri(uri);
    if method == "POST" {
        req = req.header("content-type", "application/json");
    }
    let mut req = req.body(body).unwrap();
    let peer: SocketAddr = format!("{peer}:4000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(peer));
    req
}

async fn ask(app: &axum::Router, peer: &str, uri: &str) -> Response {
    let req = from(peer, "GET", uri, Body::empty());
    app.clone().oneshot(req).await.unwrap()
}

/// The answer is the refusal of an address with too many open requests.
async fn is_refused(refused: Response) -> Value {
    let headers = header_pairs(refused.headers());
    let retry = ("retry-after".to_string(), "5".to_string());
    assert!(headers.contains(&retry), "{headers:?}");
    let (status, kind, problem) = answer(refused).await;
    assert_eq!((status, kind.as_str()), (429, "application/problem+json"));
    assert_eq!(problem["code"], "TOO_MANY_OPEN_REQUESTS", "{problem}");
    problem
}

/// A body of so many bytes, of which none ever comes.
fn silent() -> Body {
    Body::from_stream(stream::pending::<Result<Bytes, std::io::Error>>())
}

#[tokio::test]
async fn an_address_has_so_many_open_requests_and_the_others_are_served() {
    with_env(true, |env| async move {
        let holds = Holds {
            requests: Arc::new(Slots::new(2)),
            ..Holds::default()
        };
        let app = app(&env, holds);
        // Two answers that nobody has read to their end, one of the API and one of the admin.
        let first = ask(&app, "203.0.113.1", "/server/info").await;
        let second = ask(&app, "203.0.113.1", "/admin/boot.js").await;
        assert_eq!(
            [first.status(), second.status()].map(|s| s.as_u16()),
            [200, 200]
        );
        let problem = is_refused(ask(&app, "203.0.113.1", "/server/info").await).await;
        assert_eq!(problem["instance"], "/server/info");
        is_refused(ask(&app, "203.0.113.1", "/admin/boot.js").await).await;
        // Nothing of the body is read, also not for old keys.
        let write = from("203.0.113.1", "POST", "/items/articles", silent());
        let refused = tokio::time::timeout(Duration::from_secs(20), app.clone().oneshot(write));
        is_refused(refused.await.expect("the body is waited for").unwrap()).await;
        // A probe is never locked out, and another address has its own slots.
        assert_eq!(ask(&app, "203.0.113.1", "/server/ping").await.status(), 200);
        assert_eq!(ask(&app, "203.0.113.2", "/server/info").await.status(), 200);
        // An answer that was read to its end, or given up, is no longer open.
        let (_, _, info) = answer(first).await;
        assert!(info["data"].is_object(), "{info}");
        let third = ask(&app, "203.0.113.1", "/server/info").await;
        assert_eq!(third.status(), 200);
        drop(second);
        // So is a request whose client goes away before it has an answer.
        let sent = from("203.0.113.1", "POST", "/auth/login", silent());
        let gone = tokio::time::timeout(SHORT, app.clone().oneshot(sent)).await;
        assert!(gone.is_err(), "it was answered without its body");
        assert_eq!(ask(&app, "203.0.113.1", "/server/info").await.status(), 200);
    })
    .await;
}

/// Closest test: `an_upload_without_room_waits_and_is_refused_with_retry_after_when_it_waited_too_long` of
/// `crates/server/tests/files_room.rs`, whose room is that of the uploads.
#[tokio::test]
async fn without_room_for_a_body_the_answer_is_503_until_the_others_have_ended() {
    with_env(true, |env| async move {
        const FEW: usize = 64 * 1024;
        let room = Holds::room(2 * FEW, FEW, SHORT);
        let holds = Holds {
            visitor_bodies: room.clone(),
            ..Holds::default()
        };
        let app = app(&env, holds);
        // Two clients say nothing of the length of their bodies and send none of them.
        let waits = |peer: &str| {
            let sent = from(peer, "POST", "/auth/login", silent());
            tokio::spawn(app.clone().oneshot(sent))
        };
        let held = [waits("203.0.113.1"), waits("203.0.113.2")];
        while room.free() > 0 {
            tokio::time::sleep(SHORT / 10).await;
        }
        let login = json!({"email": "nobody@example.com", "password": "wrong"}).to_string();
        let post = |uri, body: String| from("203.0.113.3", "POST", uri, body.into());
        // Longer than a small body, which needs no room.
        let long = |body: &str| format!("{body}{}", " ".repeat(SMALL));
        let sign_in = || post("/auth/login", long(&login));
        let refused = common::exchange(&app, sign_in()).await;
        let code = refused.body["code"].as_str();
        assert_eq!(
            (refused.status, code),
            (503, Some("TEMPORARILY_UNAVAILABLE")),
            "{}",
            refused.body
        );
        assert_eq!(refused.all("retry-after"), ["5"]);
        // Signing in and renewing a session go on, and so does a long body of somebody who is signed in.
        let short = common::exchange(&app, post("/auth/login", login.clone())).await;
        assert_eq!(short.status, 401, "{}", short.body);
        let renewal = common::exchange(&app, post("/auth/refresh", "{}".into())).await;
        assert_eq!(renewal.status, 401, "{}", renewal.body);
        let token = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let mut save = post("/items/authors", long(r#"{"name": "Ada"}"#));
        let bearer = format!("Bearer {token}").parse().unwrap();
        save.headers_mut().insert("authorization", bearer);
        let saved = common::exchange(&app, save).await;
        assert!((200..300).contains(&saved.status), "{}", saved.body);
        // A request without a body needs no room.
        assert_eq!(ask(&app, "203.0.113.3", "/server/info").await.status(), 200);
        // The clients go away: their room is free at once.
        for client in held {
            client.abort();
            assert!(client.await.is_err_and(|e| e.is_cancelled()));
        }
        assert_eq!(room.free(), 2 * FEW);
        let answered = common::exchange(&app, sign_in()).await;
        assert_eq!(answered.status, 401, "{}", answered.body);
        assert_eq!(
            room.free(),
            2 * FEW,
            "a request that has its answer holds nothing"
        );
    })
    .await;
}
