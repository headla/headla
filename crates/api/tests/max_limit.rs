//! Issue #1490: a list answers at most a fixed number of items. A larger `limit` is refused, `limit=-1` answers everything or refuses, and
//! no list is cut without a word, on every route that takes the items query and for the lists of linked items.
//!
//! Closest test: `the_routes_read_a_limit_of_minus_one_and_zero_as_the_document_says` (`openapi_page_and_time.rs`). It cannot be extended:
//! it reads the routes with the largest number a server has by itself, and these need a server that is given a small one.

mod common;

use axum::Router;
use common::{send, sign_in};
use headla_api::{AppState, Edge};
use headla_core::MaxLimit;
use headla_services::files::Upload;
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The router over `env`, on a server whose answers hold at most `max` items.
fn holding(env: &Env, max: usize) -> Router {
    let services = Arc::new(env.offline_services());
    let max = MaxLimit::from_text(Some(&max.to_string())).unwrap();
    let edge = Edge {
        max_limit: max,
        ..Edge::standard(&services)
    };
    headla_api::router(AppState { services, edge }, Router::new())
}

/// How many items `GET path` answers.
async fn count(app: &Router, token: &str, path: &str) -> usize {
    let (status, body) = send(app, "GET", path, Some(token), "").await;
    assert_eq!(status, 200, "{path}: {body}");
    body["data"].as_array().map_or(0, Vec::len)
}

/// `GET path` is a 400 that names the largest number `max` and where the rest is read.
async fn refused(app: &Router, token: &str, path: &str, max: usize) -> String {
    let (status, body) = send(app, "GET", path, Some(token), "").await;
    assert_eq!(
        (status, &body["code"]),
        (400, &json!("INVALID_QUERY_PARAMETER")),
        "{path}: {body}"
    );
    let detail = body["detail"].as_str().unwrap_or_default().to_string();
    for word in [&format!(" {max} items"), "\"after\"", "export"] {
        assert!(detail.contains(word), "{path}, {word}: {detail}");
    }
    detail
}

/// Three files, so that each list of the test has more than one entry.
async fn three_files(env: &Env) {
    let person = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
    for n in 1..=3 {
        let up = Upload {
            filename: format!("notes-{n}.txt"),
            bytes: format!("plain words {n}").into_bytes(),
            ..Upload::default()
        };
        let services = env.offline_services();
        services.files.upload(up, &person).await.unwrap();
    }
}

#[tokio::test]
async fn every_list_answers_at_most_the_largest_number_or_says_so() {
    with_env(true, |env| async move {
        three_files(&env).await;
        let usual = common::app(&env);
        let admin = sign_in(&usual, "admin@example.com", ADMIN_PW).await;
        for list in ["/items/articles", "/files", "/users", "/roles", "/activity"] {
            refused(&usual, &admin, &format!("{list}?limit=10001"), 10_000).await;
            let every = count(&usual, &admin, &format!("{list}?limit=10000")).await;
            assert!(every > 1, "{list} has {every} entries");
            let all = format!("{list}?limit=-1");
            assert_eq!(count(&usual, &admin, &all).await, every, "{all}");

            // Exactly as many as an answer holds: all of them.
            let fits = holding(&env, every);
            assert_eq!(count(&fits, &admin, &all).await, every, "{all}");
            assert_eq!(count(&fits, &admin, list).await, every, "{list}");

            // One more than an answer holds: never a list that is cut, and still read page by page.
            let small = holding(&env, every - 1);
            let why = refused(&small, &admin, &all, every - 1).await;
            let larger = format!("{list}?limit={every}");
            assert_eq!(refused(&small, &admin, &larger, every - 1).await, why);
            let second = format!("{list}?limit={}&page=2", every - 1);
            assert_eq!(count(&small, &admin, &second).await, 1, "{second}");
        }
    })
    .await;
}

/// `/users` and `/roles` answer everybody when nobody gives a `limit`, so there too a longer list is refused and not cut; the other lists
/// answer their usual page, of no more than an answer holds.
#[tokio::test]
async fn a_list_without_a_limit_is_a_page_or_everything() {
    with_env(true, |env| async move {
        let app = holding(&env, 2);
        let admin = sign_in(&app, "admin@example.com", ADMIN_PW).await;
        for list in ["/users", "/roles"] {
            refused(&app, &admin, list, 2).await;
            assert_eq!(count(&app, &admin, &format!("{list}?limit=0")).await, 0);
        }
        assert_eq!(count(&app, &admin, "/items/articles").await, 2);
        assert_eq!(count(&app, &admin, "/activity").await, 2);
        refused(&app, &admin, "/items/articles?after=start&limit=-1", 2).await;
        refused(&app, &admin, "/jobs?limit=3", 2).await;
        refused(&app, &admin, "/items/articles/1/revisions?limit=3", 2).await;
        a_page_needs_a_limit(&app, &admin).await;
        // An address that does not exist reads its query like the others.
        refused(&app, &admin, "/nothing-here?limit=3", 2).await;
        let (status, _) = send(&app, "GET", "/nothing-here?limit=2", Some(&admin), "").await;
        assert_eq!(status, 404);
    })
    .await;
}

/// The router of a server with the usual numbers and an administrator's token, after the articles 1 to 3 were linked to author 1 by
/// `checked_by`, which the author shows as `written`.
async fn three_written(env: &Env) -> (Router, String) {
    let usual = common::app(env);
    let admin = sign_in(&usual, "admin@example.com", ADMIN_PW).await;
    let link = json!({"kind": "o2m", "collection": "authors", "related": "articles", "field": "checked_by", "alias": "written"});
    let linked = json!({"keys": [1, 2, 3], "data": {"checked_by": 1}});
    for (method, path, body) in [
        ("POST", "/relations", link),
        ("PATCH", "/items/articles", linked),
    ] {
        let (status, v) = send(&usual, method, path, Some(&admin), &body.to_string()).await;
        assert_eq!(status, 200, "{method} {path}: {v}");
    }
    (usual, admin)
}

/// Issue #1633: on `app`, whose answers hold 2 entries, `/users` and `/roles` have no usual page, so there `page` alone is refused; with a
/// `limit` the pages hold everybody once and end. The items have a usual page and answer as before.
async fn a_page_needs_a_limit(app: &Router, admin: &str) {
    for list in ["/users", "/roles"] {
        for asked in ["page=2", "page=1&offset=1", "page=2&limit=-1"] {
            let path = format!("{list}?{asked}");
            let (status, body) = send(app, "GET", &path, Some(admin), "").await;
            assert_eq!(
                (status, &body["code"]),
                (400, &json!("INVALID_QUERY_PARAMETER")),
                "{path}: {body}"
            );
            let detail = body["detail"].as_str().unwrap_or_default();
            assert!(detail.contains("needs a \"limit\""), "{path}: {detail}");
        }
        let mut read: Vec<String> = vec![];
        for page in 1..=20 {
            let path = format!("{list}?limit=2&page={page}");
            let (_, body) = send(app, "GET", &path, Some(admin), "").await;
            let rows = body["data"].as_array().cloned().unwrap_or_default();
            if rows.is_empty() {
                break;
            }
            read.extend(rows.iter().map(|r| r["id"].to_string()));
        }
        let mut once = read.clone();
        once.sort();
        once.dedup();
        assert!(
            read.len() > 2 && once.len() == read.len(),
            "{list}: {read:?}"
        );
        let last = format!("{list}?limit=2&page={}", read.len().div_ceil(2) + 1);
        assert_eq!(count(app, admin, &last).await, 0, "{last}");
    }
    let ids = async |path: &str| {
        let (status, body) = send(app, "GET", path, Some(admin), "").await;
        assert_eq!(status, 200, "{path}: {body}");
        body["data"].clone()
    };
    let second = ids("/items/articles?sort=id&fields=id&page=2").await;
    assert_eq!(second, json!([{"id": 3}, {"id": 4}]));
}

/// A client reads the largest number where it reads what the person may do, so it can page a list without a refusal first (issue #1633).
/// Closest test: `the_demo_administrator_reads_what_they_may_do` (`abilities.rs`), whose server has the number every server starts with.
#[tokio::test]
async fn the_abilities_name_the_largest_number_of_the_server() {
    with_env(true, |env| async move {
        let admin = sign_in(&common::app(&env), "admin@example.com", ADMIN_PW).await;
        for max in [3, 10_000] {
            let app = holding(&env, max);
            let (status, body) = send(&app, "GET", "/users/me/abilities", Some(&admin), "").await;
            assert_eq!((status, &body["data"]["max_limit"]), (200, &json!(max)));
        }
    })
    .await;
}

#[tokio::test]
async fn the_items_a_field_links_count_too() {
    with_env(true, |env| async move {
        let (usual, admin) = three_written(&env).await;
        let list = "/items/authors?limit=1&sort=id&fields=id,written.id";
        let (_, body) = send(&usual, "GET", list, Some(&admin), "").await;
        assert_eq!(
            body["data"],
            json!([{"id": 1, "written": [{"id": 1}, {"id": 2}, {"id": 3}]}])
        );

        let small = holding(&env, 2);
        let one = "/items/authors/1?fields=";
        for path in [
            list.to_string(),
            format!("{one}written.id"),
            format!("{one}written"),
        ] {
            let why = refused(&small, &admin, &path, 2).await;
            assert!(why.contains("\"written\""), "{path}: {why}");
        }
        // Three articles show the same author with the same three articles: nine items, although only three links are read.
        let shared = "/items/articles?limit=3&sort=id&fields=checked_by.written.id";
        assert_eq!(count(&holding(&env, 9), &admin, shared).await, 3);
        refused(&holding(&env, 8), &admin, shared, 8).await;
        let (status, plain) = send(&small, "GET", &format!("{one}*"), Some(&admin), "").await;
        assert_eq!(
            (status, plain["data"].get("written")),
            (200, None::<&Value>)
        );
    })
    .await;
}

/// The answer of a write counts the same; the write is done, so an answer that would hold more names the items only. Closest test:
/// `the_items_a_field_links_count_too` above, which reads: it was one test with this one and too long.
#[tokio::test]
async fn the_answer_of_a_write_that_would_hold_more_names_the_items_only() {
    with_env(true, |env| async move {
        let (_, admin) = three_written(&env).await;
        let changed = json!({"keys": [3, 1, 2], "data": {"checked_by": 1}}).to_string();
        let write = "/items/articles?fields=id,checked_by.written.id";
        let written = json!({"written": [{"id": 1}, {"id": 2}, {"id": 3}]});
        let whole = [3, 1, 2].map(|id| json!({"id": id, "checked_by": written}));
        for (most, items) in [
            (9, json!(whole)),
            (8, json!([{"id": 3}, {"id": 1}, {"id": 2}])),
        ] {
            let app = holding(&env, most);
            let (status, body) = send(&app, "PATCH", write, Some(&admin), &changed).await;
            assert_eq!((status, &body["data"]), (200, &items), "{most}");
        }
        let single = "/items/articles/1?fields=id,checked_by.written.id";
        let (first, by) = (json!({"id": 1}), json!({"checked_by": 1}).to_string());
        for (most, item) in [(3, &whole[1]), (2, &first)] {
            let app = holding(&env, most);
            let (status, body) = send(&app, "PATCH", single, Some(&admin), &by).await;
            assert_eq!((status, &body["data"]), (200, item), "{most}");
        }
    })
    .await;
}

/// The export stays the way to read more than an answer holds; one item of it links at most ten times as many (issue #1565). Closest test:
/// `the_items_a_field_links_count_too` above, which reads lists: it was one test with this one and too long.
#[tokio::test]
async fn an_export_holds_more_and_one_item_of_it_ten_times_as_many() {
    with_env(true, |env| async move {
        let (usual, admin) = three_written(&env).await;
        let file = headla_testkit::http::request(
            "GET",
            "/export/authors?fields=id,written.id",
            Some(&admin),
            "",
        );
        let answer = tower::ServiceExt::oneshot(holding(&env, 2), file)
            .await
            .unwrap();
        assert_eq!(answer.status(), 200);
        // By the number of this server: here ten.
        let many: Vec<Value> = (0..10)
            .map(|n| json!({"title": format!("More {n}"), "checked_by": 1}))
            .collect();
        let more = json!(many).to_string();
        let (status, made) = send(&usual, "POST", "/items/articles", Some(&admin), &more).await;
        assert_eq!(status, 200, "{made}");
        let export = "/export/authors?fields=id,written.id&filter[id][_eq]=1";
        refused(&holding(&env, 1), &admin, export, 10).await;
    })
    .await;
}
