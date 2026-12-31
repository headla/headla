//! The time limit of the queries of a request (issue #1491; OWASP ASVS 5.0.0 V15.2.2 and V13.1.3): PostgreSQL ends a query that takes
//! longer, the caller gets a `503` that says what to do, and the connection serves the next request. An export and an index build take
//! the time they need.
//!
//! The closest tests are `the_project_wide_search_is_served_at_its_path_and_reads_its_limit` in `search_route.rs` (a request through the
//! router of this crate) and `an_export_is_a_csv_of_what_the_filter_finds_as_the_caller_may_read_it` in `crates/server/tests/items_export.rs`.
//! They cannot be extended: these requests need services of their own, with one connection and a short limit, and a table that is slow.

mod common;

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use headla_testkit::http::{answer, request};
use headla_testkit::wait::{wait_for_lock_waiters, LOCKS};
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::Value;
use std::future::Future;
use std::time::{Duration, Instant};
use tower::ServiceExt;

/// Short for a test, and long enough for every ordinary query on a busy machine.
const LIMIT: Duration = Duration::from_secs(2);

/// Every article a visitor reads takes PostgreSQL most of a second: the three published ones take longer than [`LIMIT`].
async fn slow_articles(env: &Env) {
    let sql = "CREATE POLICY slow ON articles AS RESTRICTIVE FOR SELECT USING (pg_sleep(0.9) IS NOT NULL)";
    env.beside(sql).await;
}

#[tokio::test]
async fn a_query_over_the_limit_is_a_503_and_the_next_request_works_on_the_same_connection() {
    with_env(true, |env| async move {
        let (services, connection) = env.services_with_limit(LIMIT);
        let app = common::app_over(services);
        let before = connection.state().await;
        slow_articles(&env).await;
        let (st, v) = common::send(&app, "GET", "/items/articles", None, "").await;
        assert_eq!(
            (st, &v["code"]),
            (503, &"REQUEST_TOOK_TOO_LONG".into()),
            "{v}"
        );
        let said = v["detail"].as_str().unwrap_or_default();
        assert!(
            said.contains("too long") && said.contains("filter") && said.contains("index"),
            "{v}"
        );
        env.beside("DROP POLICY slow ON articles").await;
        let (st, v) = common::send(&app, "GET", "/items/articles", None, "").await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(v["data"].as_array().map(Vec::len), Some(3), "{v}");
        let after = connection.state().await;
        assert_eq!(before, after, "one connection, which keeps no limit");
        assert_eq!(after.1, "0");
    })
    .await;
}

#[tokio::test]
async fn an_export_takes_the_time_it_needs() {
    with_env(true, |env| async move {
        let app = common::app_over(env.services_with_limit(LIMIT).0);
        slow_articles(&env).await;
        let start = Instant::now();
        let req = request("GET", "/export/articles?fields=title", None, "");
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
            .await
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&bytes).lines().count(),
            4,
            "the head and three articles"
        );
        assert!(start.elapsed() > LIMIT, "it took longer than the limit");
    })
    .await;
}

/// The answer of `app` to `change` while locks are held for longer than the limit, until `release` gives them back; the change has to wait
/// for them.
async fn answer_behind<E: std::fmt::Debug>(
    app: &Router,
    release: impl Future<Output = Result<(), E>>,
    change: Request<Body>,
) -> (u16, Value) {
    let change = async {
        let made = app.clone().oneshot(change).await.unwrap();
        (answer(made).await, Instant::now())
    };
    let finish = async {
        tokio::time::sleep(LIMIT + Duration::from_secs(1)).await;
        let at = Instant::now();
        release.await.unwrap();
        at
    };
    let (((st, _, v), done), released) = tokio::join!(change, finish);
    assert!(done > released, "the change waited for the lock: {v}");
    (st, v)
}

/// The build waits behind a write that is not finished, as it does on a table in use, for longer than the limit.
#[tokio::test]
async fn an_index_build_takes_the_time_it_needs() {
    with_env(true, |env| async move {
        let app = common::app_over(env.services_with_limit(LIMIT).0);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let write = env
            .open_beside("LOCK TABLE articles IN ROW EXCLUSIVE MODE")
            .await;
        let body = r#"{"fields": ["title", "views"]}"#;
        let build = request("POST", "/indexes/articles", Some(&admin), body);
        let (st, v) = answer_behind(&app, write.rollback(), build).await;
        assert_eq!(st, 200, "{v}");
    })
    .await;
}

/// The conversion to a one-to-one looks for shared targets for as long as that takes; its preview, which changes nothing, has the limit
/// (issue #1603). The closest test is `an_index_build_takes_the_time_it_needs` above, about a change that reads nothing before its transaction.
#[tokio::test]
async fn a_one_to_one_conversion_takes_the_time_it_needs_and_its_preview_ends_at_the_limit() {
    with_env(true, |env| async move {
        let app = common::app_over(env.services_with_limit(LIMIT).0);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let lock = "LOCK TABLE articles IN ACCESS EXCLUSIVE MODE";
        let body = r#"{"collection": "articles", "field": "author"}"#;
        let held = env.open_beside(lock).await;
        let preview = "/relations/convert?preview=true";
        let sent = common::send(&app, "POST", preview, Some(&admin), body);
        let ended = tokio::time::timeout(LIMIT * 5, sent).await;
        held.rollback().await.unwrap();
        let (st, v) = ended.expect("nothing ended the preview");
        let long = (503, &"REQUEST_TOOK_TOO_LONG".into());
        assert_eq!((st, &v["code"]), long, "{v}");
        let held = env.open_beside(lock).await;
        let convert = request("POST", "/relations/convert", Some(&admin), body);
        let (st, v) = answer_behind(&app, held.rollback(), convert).await;
        // The demo has authors of several articles, which only the finished check can tell.
        assert_eq!((st, &v["code"]), (409, &"STATE_CONFLICT".into()), "{v}");
    })
    .await;
}

/// The closest test is `a_query_over_the_limit_is_a_503_and_the_next_request_works_on_the_same_connection` above, about one slow query of a
/// list. Here nothing is slow: the look-up of the session and the save of the role (issue #1583) wait behind the lock of another connection.
#[tokio::test]
async fn a_session_look_up_and_a_role_change_that_wait_behind_a_lock_are_a_503() {
    with_env(true, |env| async move {
        let app = common::app_over(env.services_with_limit(LIMIT).0);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let (_, roles) = common::send(&app, "GET", "/roles", Some(&admin), "").await;
        let editor = roles["data"].as_array().and_then(|all| {
            let found = all.iter().find(|r| r["name"] == "Editor");
            found.and_then(|r| r["id"].as_str())
        });
        let path = format!("/roles/{}", editor.expect("the demo has editors"));
        let change = || {
            let body = r#"{"description": "Changed"}"#;
            let sent = common::send(&app, "PATCH", &path, Some(&admin), body);
            tokio::time::timeout(LIMIT * 5, sent)
        };
        for lock in [
            "LOCK TABLE headla_sessions IN ACCESS EXCLUSIVE MODE",
            "LOCK TABLE headla_roles IN SHARE MODE",
        ] {
            let held = env.open_beside(lock).await;
            let ended = change().await;
            held.rollback().await.unwrap();
            let (st, v) = ended.unwrap_or_else(|_| panic!("nothing ended it: {lock}"));
            assert_eq!(
                (st, &v["code"]),
                (503, &"REQUEST_TOOK_TOO_LONG".into()),
                "{lock}: {v}"
            );
        }
        let (_, v) = common::send(&app, "GET", &path, Some(&admin), "").await;
        assert_ne!(v["data"]["description"], "Changed", "nothing was saved");
        let (st, v) = change().await.expect("no lock is left");
        assert_eq!(st, 200, "{v}");
    })
    .await;
}

/// Issue #1583: more exports than the pool has connections wait behind a lock, as slow ones do, and a visitor still reads another collection.
/// The closest test is `an_export_takes_the_time_it_needs` above, with one export and one connection.
#[tokio::test]
async fn an_ordinary_request_is_answered_while_more_exports_than_turns_are_slow() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let mut lock = env
            .open_beside("LOCK TABLE articles IN ACCESS EXCLUSIVE MODE")
            .await;
        let mut exports = tokio::task::JoinSet::new();
        for _ in 0..12 {
            let req = request("GET", "/export/articles?fields=title", None, "");
            let sent = app.clone().oneshot(req);
            exports.spawn(async move { sent.await.unwrap().status().as_u16() });
        }
        wait_for_lock_waiters(&mut lock, 1, LOCKS).await;
        let (st, v) = common::send(&app, "GET", "/items/authors", None, "").await;
        let waiting = wait_for_lock_waiters(&mut lock, 1, LOCKS).await.len();
        lock.rollback().await.unwrap();
        assert_eq!(st, 200, "{v}");
        assert_eq!(waiting, 1, "the connections that exports of visitors hold");
        let answers = exports.join_all().await;
        assert_eq!(answers, [200; 12], "each export had its turn");
    })
    .await;
}
