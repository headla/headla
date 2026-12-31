//! Visitors cannot hold all database connections (issue #1861; OWASP ASVS 5.0.0 V15.2.2): their slow queries wait for one another, never a
//! person or an API token, and they end sooner than those of the others.
//!
//! The closest test is `an_ordinary_request_is_answered_while_more_exports_than_turns_are_slow` in `query_time.rs`, about exports, which take
//! turns. It cannot be extended: there a visitor has to be answered, and here a visitor is the one who has to wait.
//!
//! Nor do they keep a person who is signed out from signing in (issue #1924): `crates/api/src/http/middleware/visitors.rs` lists those routes.

mod common;

use axum::http::HeaderValue;
use axum::Router;
use common::{as_admin, send};
use headla_testkit::http::request;
use headla_testkit::wait::{at_least, together, wait_for_lock_waiters, LOCKS, WORKER};
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::task::JoinSet;
use tower::ServiceExt;

/// The connections visitors have.
const THEIRS: i64 = 2;

/// The connections kept for signing in.
const SIGN_IN: i64 = 2;

/// Shorter than the wait for a connection (5 seconds), and long enough for an ordinary request on a busy machine.
const AT_ONCE: Duration = Duration::from_secs(4);

/// Twelve visitors who read the articles at the same moment: more than all connections of a server.
fn flood(app: &Router) -> JoinSet<u16> {
    let mut visitors = JoinSet::new();
    for _ in 0..12 {
        let read = app
            .clone()
            .oneshot(request("GET", "/items/articles", None, ""));
        visitors.spawn(async move { read.await.unwrap().status().as_u16() });
    }
    visitors
}

/// An API token of the administrator with a role that reads the authors.
async fn api_token(app: &Router, admin: &str) -> String {
    let (_, roles) = send(app, "GET", "/roles", Some(admin), "").await;
    let all = roles["data"].as_array().cloned().unwrap_or_default();
    let role = all.iter().find(|r| r["name"] == "Editor");
    let role = role.expect("the demo has editors")["id"].clone();
    let body = json!({"name": "reader", "role": role}).to_string();
    let (st, made) = send(app, "POST", "/tokens", Some(admin), &body).await;
    assert!(st < 300, "{made}");
    let secret = made["data"]["secret"].as_str();
    secret.expect("a new token is shown once").to_string()
}

/// The answer to a request that has to come although others hold every connection they may have.
async fn at_once(app: &Router, ask: (&str, &str), token: Option<&str>, body: &str) -> Value {
    let start = Instant::now();
    let (st, v) = send(app, ask.0, ask.1, token, body).await;
    let took = start.elapsed();
    assert!((200..300).contains(&st), "{ask:?} after {took:?}: {st} {v}");
    assert!(took < AT_ONCE, "{ask:?}: {took:?}");
    v
}

#[tokio::test]
async fn slow_queries_of_visitors_hold_half_of_the_connections_and_nobody_else_waits() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let token = api_token(&app, &admin).await;
        let (_, session) = send(&app, "POST", "/auth/login", None, &login()).await;
        let renewal = json!({"refresh_token": session["data"]["refresh_token"]}).to_string();
        let mut lock = env
            .open_beside("LOCK TABLE articles IN ACCESS EXCLUSIVE MODE")
            .await;
        let mut visitors = flood(&app);
        wait_for_lock_waiters(&mut lock, THEIRS, LOCKS).await;
        for who in [&admin, &token] {
            at_once(&app, ("GET", "/items/authors"), Some(who), "").await;
        }
        // The browser of a signed-in person renews the session without an access token.
        at_once(&app, ("POST", "/auth/refresh"), None, &renewal).await;
        // Whoever sends a token that is nobody's is a visitor, also where no route asks who they are.
        let refused = [
            (None, ("GET", "/items/authors"), ""),
            (Some("hla_nobody"), ("GET", "/"), ""),
            (Some("nobody"), ("GET", "/server/info"), ""),
        ];
        // All at the same moment: they wait for a connection for half of the time the slow queries may take.
        let asked = refused.map(|(junk, ask, body)| send(&app, ask.0, ask.1, junk, body));
        for ((_, ask, _), (st, v)) in refused.iter().zip(together(asked).await) {
            let busy = (503, &json!("TEMPORARILY_UNAVAILABLE"));
            assert_eq!((st, &v["code"]), busy, "{ask:?}: {v}");
        }
        let waiting = wait_for_lock_waiters(&mut lock, THEIRS, LOCKS).await;
        assert_eq!(waiting.len(), 2, "the connections of the visitors");
        // The clients go away. PostgreSQL goes on with what they asked for, but not for long, although nothing gives the articles free.
        visitors.shutdown().await;
        at_once(&app, ("GET", "/items/authors"), Some(&admin), "").await;
        let gone = Instant::now();
        while send(&app, "GET", "/items/authors", None, "").await.0 != 200 {
            assert!(gone.elapsed().as_secs() < 20, "visitors are served again");
        }
        lock.rollback().await.unwrap();
        assert_eq!(flood(&app).join_all().await, [200; 12]);
    })
    .await;
}

/// The other way round: a visitor takes none of the connections of the others, not even for what is read before the route is known, and a
/// person who resets a password takes none either: the save is a task of its own (issue #1978). The first set-up is shown in
/// `setup_switch.rs`, a sign-up with a provider in `renewal/provider.rs`. The closest test is the one above; it cannot be extended, because
/// what is read before the route is never slow.
#[tokio::test]
async fn a_visitor_is_answered_without_a_connection_of_the_others() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let workers = env.mail_workers();
        let new_password = reset_link(&env, &app).await;
        workers.stop().await;
        let all = env.take_connections_of_others().await;
        at_once(&app, ("GET", "/items/articles"), None, "").await;
        at_once(&app, ("POST", "/auth/password/set"), None, &new_password).await;
        drop(all);
    })
    .await;
}

/// The body of the administrator's sign-in.
fn login() -> String {
    json!({"email": "admin@example.com", "password": ADMIN_PW}).to_string()
}

/// The first step of a password reset, the request for the link; the answer is the body of the second, a new password with that link.
async fn reset_link(env: &Env, app: &Router) -> String {
    let ask = json!({"email": "editor@example.com"}).to_string();
    at_once(app, ("POST", "/auth/password/forgot"), None, &ask).await;
    let sent = at_least("mails", 1, WORKER, || env.mails()).await;
    let secret = sent[0].split("token=").nth(1).unwrap_or_default();
    let hex = |c: &char| c.is_ascii_hexdigit();
    let secret: String = secret.chars().take_while(hex).collect();
    json!({"token": secret, "password": "a brand new password 91"}).to_string()
}

/// The closest test is `slow_queries_of_visitors_hold_half_of_the_connections_and_nobody_else_waits`, with the same flood; it is about who
/// waits and at its full length, and this one about a person who is signed out.
#[tokio::test]
async fn slow_queries_of_visitors_keep_nobody_from_signing_in() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let workers = env.mail_workers();
        let mut lock = env
            .open_beside("LOCK TABLE articles IN ACCESS EXCLUSIVE MODE")
            .await;
        let mut visitors = flood(&app);
        wait_for_lock_waiters(&mut lock, THEIRS, LOCKS).await;
        // What the sign-in page reads first.
        at_once(&app, ("GET", "/setup"), None, "").await;
        at_once(&app, ("GET", "/auth/methods"), None, "").await;
        // A token that is nobody's changes nothing.
        for junk in [None, Some("hla_nobody"), Some("nobody")] {
            at_once(&app, ("POST", "/auth/login"), junk, &login()).await;
        }
        let start = ("POST", "/auth/password/start");
        at_once(&app, start, None, &login()).await;
        let new_password = reset_link(&env, &app).await;
        at_once(&app, ("POST", "/auth/password/set"), None, &new_password).await;
        let waiting = wait_for_lock_waiters(&mut lock, THEIRS, LOCKS).await;
        assert_eq!(waiting.len(), 2, "the visitors still hold all of theirs");
        visitors.shutdown().await;
        lock.rollback().await.unwrap();
        workers.stop().await;
    })
    .await;
}

/// The other side of the reserve: sign-ins that are slow hold it and nothing else. The closest test is the one above; there the sign-ins
/// have to be answered, and here they are the ones who wait.
#[tokio::test]
async fn many_sign_ins_at_once_keep_no_person_and_no_visitor_from_reading() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        // A sign-in notes the browser it comes from, so each one waits here with its connection.
        let mut lock = env
            .open_beside("LOCK TABLE headla_devices IN ACCESS EXCLUSIVE MODE")
            .await;
        let mut sign_ins = JoinSet::new();
        for _ in 0..12 {
            let mut req = request("POST", "/auth/login", None, &login());
            let browser = HeaderValue::from_static("Mozilla/5.0 (Test)");
            req.headers_mut().insert("user-agent", browser);
            sign_ins.spawn(app.clone().oneshot(req));
        }
        wait_for_lock_waiters(&mut lock, SIGN_IN, LOCKS).await;
        for who in [Some(admin.as_str()), None] {
            at_once(&app, ("GET", "/items/articles"), who, "").await;
        }
        let waiting = wait_for_lock_waiters(&mut lock, SIGN_IN, LOCKS).await;
        assert_eq!(waiting.len(), 2, "sign-ins hold their own and no other");
        sign_ins.shutdown().await;
        lock.rollback().await.unwrap();
        at_once(&app, ("POST", "/auth/login"), None, &login()).await;
    })
    .await;
}
