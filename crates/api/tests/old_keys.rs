//! The notice an old key carries through the API router of this crate (issue #633): `Deprecation` and `Sunset` on an answer
//! that works, none on an answer that refuses (status 400 and up), and none on the new key.
//!
//! The closest test is `the_old_key_answers_with_deprecation_until_it_ends` in `crates/server/tests/rename.rs`, which asks the
//! same requests through the whole app. It cannot be extended for this: the merge gate's mutation run (#521) runs only the tests
//! of the crate it changes, so the check of the answer status in `middleware::alias` needs a test in `headla-api`. For the same reason the
//! tests of the callers who may not use what was renamed (issue #1429) stand here too, beside `crates/server/tests/hidden_old_keys.rs`.

mod common;
#[path = "old_keys/slow_bodies.rs"]
mod slow_bodies;

use headla_api::{AppState, Edge};
use headla_core::{ApiLimits, TrustedProxies};
use headla_services::ApiLimiter;
use headla_testkit::http::request;
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

/// Seconds since 1970 by this machine's clock.
fn clock() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// (status, deprecation header, sunset header) of `GET path` sent with `token`.
async fn get(app: &axum::Router, path: &str, token: &str) -> (u16, Option<String>, Option<String>) {
    let resp = app
        .clone()
        .oneshot(request("GET", path, Some(token), ""))
        .await
        .unwrap();
    let header = |n: &str| {
        resp.headers()
            .get(n)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let heads = (header("deprecation"), header("sunset"));
    let (status, _, _) = common::read("GET", path, resp).await;
    (status, heads.0, heads.1)
}

#[tokio::test]
async fn the_notice_is_on_an_answer_that_works_and_not_on_one_that_refuses() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let login = json!({"email": "admin@example.com", "password": ADMIN_PW}).to_string();
        let (st, body) = common::call(&app, request("POST", "/auth/login", None, &login)).await;
        assert_eq!(st, 200, "{body}");
        let t = body["data"]["access_token"].as_str().unwrap().to_string();
        let rename = json!({"to": "posts", "alias_days": 7}).to_string();
        let rename = request("POST", "/collections/articles/rename", Some(&t), &rename);
        let start = clock();
        let (st, made) = common::call(&app, rename).await;
        let end = clock();
        assert_eq!(st, 200, "{made}");

        // An answer that works (200) carries both headers; the new key carries neither.
        let (st, dep, sun) = get(&app, "/items/articles", &t).await;
        assert_eq!(st, 200);
        // `Deprecation: @<seconds>` is the moment of the rename, read by the clock around the request (issue #739).
        let since = dep
            .as_deref()
            .and_then(|d| d.strip_prefix('@')?.parse::<i64>().ok());
        assert!(
            since.is_some_and(|s| (start..=end).contains(&s)),
            "{dep:?} in {start}..={end}"
        );
        assert!(sun.is_some_and(|s| s.ends_with("GMT")), "sunset");
        assert_eq!(get(&app, "/items/posts", &t).await, (200, None, None));

        // An answer that refuses (400) says nothing about the old key.
        let (st, dep, sun) = get(&app, "/items/articles?filter[nope][_eq]=1", &t).await;
        assert_eq!(st, 400, "a filter on a field that does not exist");
        assert_eq!((dep, sun), (None, None));

        // Issue #1520: the old and the new key of a field are one parameter, so a filter by both is one given twice.
        let rename = json!({"to": "headline", "alias_days": 7}).to_string();
        let rename = request("POST", "/fields/posts/title/rename", Some(&t), &rename);
        let (st, made) = common::call(&app, rename).await;
        assert_eq!(st, 200, "{made}");
        let old = "/items/posts?filter[title][_eq]=a";
        assert_eq!(get(&app, old, &t).await.0, 200, "the old key works");
        let both = "/items/posts?filter[title][_eq]=a&filter[headline][_eq]=b";
        assert_eq!(get(&app, both, &t).await.0, 400, "both keys");
    })
    .await;
}

/// The administrator's token on `app`, after `authors.email` became `contact` and `articles` became `posts`, each with an old key.
async fn renamed(app: &axum::Router) -> String {
    let admin = common::sign_in(app, "admin@example.com", ADMIN_PW).await;
    for (uri, to) in [
        ("/fields/authors/email/rename", "contact"),
        ("/collections/articles/rename", "posts"),
    ] {
        let body = json!({"to": to, "alias_days": 7}).to_string();
        let (st, v) = common::send(app, "POST", uri, Some(&admin), &body).await;
        assert_eq!(st, 200, "{uri}: {v}");
    }
    admin
}

/// Issue #1581: a filter in brackets that is too deep is refused by the new and by the old key of the collection, with and
/// without an account, and the server goes on. 60,000 brackets once ended the process; an address that long is not read any more (issue #1861).
#[tokio::test]
async fn a_filter_in_brackets_that_is_too_deep_is_refused_by_the_new_and_the_old_key() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let t = renamed(&app).await;
        for collection in ["posts", "articles"] {
            // One at the limit is read: the answer is about the field it names, not about its depth.
            let uri = format!("/items/{collection}?filter{}=x", "[a]".repeat(127));
            let (st, v) = common::send(&app, "GET", &uri, Some(&t), "").await;
            assert_eq!(st, 400, "{collection}: {v}");
            assert_eq!(v["detail"], "Invalid filter key \"a\" on \"posts\".");
            for deep in ["[a]".repeat(128), "[".repeat(32_000)] {
                let uri = format!("/items/{collection}?filter{deep}=x");
                for token in [Some(t.as_str()), None] {
                    let (st, v) = common::send(&app, "GET", &uri, token, "").await;
                    assert_eq!(st, 400, "{collection}: {v}");
                    assert_eq!(v["code"], "INVALID_QUERY_PARAMETER", "{v}");
                    let said = "\"filter\" may have at most 127 parts in brackets.";
                    assert_eq!(v["detail"], said);
                }
            }
            let uri = format!("/items/{collection}?filter{}=x", "[".repeat(60_000));
            let (st, v) = common::send(&app, "GET", &uri, Some(&t), "").await;
            assert_eq!((st, &v["code"]), (414, &json!("ADDRESS_TOO_LONG")));
        }
        assert_eq!(
            get(&app, "/items/posts", &t).await.0,
            200,
            "it still answers"
        );
    })
    .await;
}

/// The answer to `method uri` sent with `token`: its status, what it says and whether it carries the notice of an old key.
async fn told(
    app: &axum::Router,
    (method, uri): (&str, &str),
    token: Option<&str>,
) -> (u16, String, bool) {
    let a = common::exchange(app, request(method, uri, token, "")).await;
    let notice = !a.all("deprecation").is_empty() || !a.all("sunset").is_empty();
    (a.status, a.body.to_string(), notice)
}

#[tokio::test]
async fn an_old_key_is_read_only_for_a_caller_who_may_use_what_it_names() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = renamed(&app).await;
        // The public reads the authors without `contact`.
        let sort = ("GET", "/items/authors?sort=email");
        assert_eq!(told(&app, sort, Some(&admin)).await.0, 200);
        let (st, said, notice) = told(&app, sort, None).await;
        assert_eq!((st, notice), (400, false), "{said}");
        assert!(
            said.contains("\\\"email\\\"") && !said.contains("contact"),
            "{said}"
        );
        // A refused token has no caller: the refusal names the address as it was sent.
        let read = ("GET", "/items/articles");
        let (st, said, notice) = told(&app, read, Some("not-a-token")).await;
        assert_eq!((st, notice), (401, false));
        assert!(said.contains("/items/articles"), "{said}");
        // `OPTIONS` asks for no item, so it tells nobody of the new key.
        let (_, said, notice) = told(&app, ("OPTIONS", "/items/articles"), Some(&admin)).await;
        assert!(!notice && !said.contains("posts"), "{said}");
        assert!(told(&app, read, None).await.2, "the public reads the posts");
        // Whoever still has to set up two-factor sign-in is refused, and may use nothing until then.
        let author = common::sign_in(&app, "author@example.com", AUTHOR_PW).await;
        let on = json!({"require_two_factor": true}).to_string();
        let (st, v) = common::send(&app, "PATCH", "/roles/author", Some(&admin), &on).await;
        assert_eq!(st, 200, "{v}");
        let (st, said, _) = told(&app, read, Some(&author)).await;
        assert_eq!(st, 403, "{said}");
        assert!(said.contains("/items/articles"), "{said}");
    })
    .await;
}

/// The keys of a body are read only where a body is written: in a JSON write of items.
#[tokio::test]
async fn the_old_keys_of_a_body_are_read_in_a_write_of_items_only() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = renamed(&app).await;
        let body = json!({"email": "new@example.com"}).to_string();
        for (method, uri, noticed) in [
            ("PATCH", "/items/authors/1", true),
            ("GET", "/items/authors/1", false),
        ] {
            let sent = request(method, uri, Some(&admin), &body);
            assert_eq!(sent.headers()["content-type"], "application/json");
            let a = common::exchange(&app, sent).await;
            assert_eq!(a.status, 200, "{method}: {}", a.body);
            assert_eq!(!a.all("deprecation").is_empty(), noticed, "{method}");
            assert_eq!(a.body["data"]["contact"], "new@example.com", "{method}");
        }
    })
    .await;
}

/// The body of a bulk delete names no fields: `keys` stays also when a field once had that key. The test above sends no `keys`.
#[tokio::test]
async fn the_body_of_a_delete_is_never_read_as_field_keys() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let ask = |method, uri, body: serde_json::Value| {
            let sent = request(method, uri, Some(&admin), &body.to_string());
            common::exchange(&app, sent)
        };
        let field = json!({"field": "keys", "type": "string"});
        ask("POST", "/fields/authors", field).await;
        let to = json!({"to": "codes", "alias_days": 3});
        let renamed = ask("POST", "/fields/authors/keys/rename", to).await;
        assert_eq!(renamed.status, 200, "{}", renamed.body);
        let new = ask("POST", "/items/authors", json!({"name": "N"})).await;
        let keys = json!({"keys": [new.body["data"]["id"]]});
        let gone = ask("DELETE", "/items/authors", keys).await;
        assert_eq!(gone.status, 204, "{}", gone.body);
    })
    .await;
}

/// The last second of a minute of the limiter's clock (6,000 is a multiple of 60).
const LAST_SECOND: u64 = 6_059;

/// Counting comes first, once for a request, whether it names an old key or not. One over the limit makes no query (issue #1864).
#[tokio::test]
async fn a_request_that_names_an_old_key_counts_once_and_before_its_token_is_read() {
    with_env(true, |env| async move {
        renamed(&common::app(&env)).await;
        let (services, one) = env.services_with_limit(Duration::from_secs(30));
        let limits = ApiLimits {
            // An address that is not known has half the limit.
            reads_per_minute: 8,
            writes_per_minute: 2,
            ..ApiLimits::default()
        };
        // The clock stands at the last second of a minute and moves only when the test says: a new minute
        // of the real clock cannot start the count again in the middle of the round.
        let now = Arc::new(AtomicU64::new(LAST_SECOND));
        let held = now.clone();
        let mut edge = Edge::new(&services, TrustedProxies::default(), limits);
        edge.limiter = Arc::new(ApiLimiter::with_clock(
            services.ctx.cache.clone(),
            limits,
            Arc::new(move || held.load(Ordering::SeqCst)),
        ));
        let app = headla_api::router(AppState { services, edge }, axum::Router::new());
        let mut statuses = vec![];
        for uri in [
            "/items/articles",
            "/items/posts",
            "/items/articles",
            "/items/posts",
        ] {
            statuses.push(told(&app, ("GET", uri), None).await.0);
        }
        assert_eq!(statuses, [200; 4]);
        // The only connection to the database is taken: a request that makes a query waits for it.
        let taken = one.db.pool.acquire().await.unwrap();
        for (uri, token) in [
            ("/items/articles", None),
            ("/items/articles", Some("not-a-token")),
            ("/items/posts", None),
            ("/fields/posts", None),
        ] {
            let answer = told(&app, ("GET", uri), token);
            let answer = tokio::time::timeout(Duration::from_secs(10), answer).await;
            let (st, said, _) = answer.unwrap_or_else(|_| panic!("{uri} made a query"));
            assert_eq!(st, 429, "{said}");
            assert!(said.contains(uri), "{said}");
        }
        drop(taken);
        let ping = told(&app, ("GET", "/server/ping"), None).await;
        assert_eq!(ping.0, 200, "the ping is never counted");
        // One second later a new minute starts and the count starts again.
        now.store(LAST_SECOND + 1, Ordering::SeqCst);
        let next = told(&app, ("GET", "/items/articles"), None).await;
        assert_eq!(next.0, 200, "a new minute passes again: {}", next.1);
    })
    .await;
}
