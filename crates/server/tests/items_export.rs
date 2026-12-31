//! Issue #525 over HTTP: a list read by cursor (`after`, `next`) and the export of a collection (`/export/{collection}`),
//! sent a batch at a time. New file because the closest tests, `api_names.rs` (the parameters of a list) and `files_ranges.rs`
//! (an answer sent a chunk at a time), each hold one other topic and the export reads the body as text, which `common::send`
//! does not keep.

mod common;

use axum::body::Body;
use axum::http::Request;
use common::{access_token, send, Services};
use headla_services::items::export::BATCH;
use headla_testkit::{with_env, ADMIN_PW};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::sync::Arc;
use tower::ServiceExt;

#[path = "items_export/edges.rs"]
mod edges;

/// Status, headers that matter and the body as text of a GET.
async fn get_text(s: &Services, token: Option<&str>, uri: &str) -> (u16, String, String, String) {
    let mut req = Request::builder().method("GET").uri(uri);
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    let resp = headla::service(s.clone())
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let head = |n: &str| {
        let v = resp.headers().get(n).and_then(|v| v.to_str().ok());
        v.unwrap_or_default().to_string()
    };
    let (status, kind, disposition) = (
        resp.status().as_u16(),
        head("content-type"),
        head("content-disposition"),
    );
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        kind,
        disposition,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

#[tokio::test]
async fn a_list_read_by_cursor_says_where_its_next_page_starts() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let page = |after: String| {
            let uri = format!(
                "/items/articles?fields=id&sort=-views&limit=4&count=estimate&after={after}"
            );
            let (s, admin) = (s.clone(), admin.clone());
            async move { send(&s, "GET", &uri, Some(&admin), Value::Null).await }
        };
        let first = page("start".into()).await;
        assert_eq!(first.status, 200, "{:?}", first.body);
        assert_eq!(first.body["data"].as_array().map(Vec::len), Some(4));
        assert!(first.body["count"]["estimate"].is_u64(), "{:?}", first.body);
        let next = first.body["next"].as_str().unwrap_or_default().to_string();
        let second = page(next).await;
        assert_eq!(second.body["data"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            second.body["next"],
            Value::Null,
            "the last page has no next"
        );
        let plain = send(
            &s,
            "GET",
            "/items/articles?limit=2",
            Some(&admin),
            Value::Null,
        )
        .await;
        assert!(
            plain.body.get("next").is_none(),
            "a list read by page is answered as before"
        );
        let mixed = send(
            &s,
            "GET",
            "/items/articles?after=start&page=2",
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(mixed.status, 400);
    })
    .await;
}

#[tokio::test]
async fn an_export_is_a_csv_of_what_the_filter_finds_as_the_caller_may_read_it() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let all = "/export/articles?fields=id,title,views&sort=id";
        let (status, kind, disposition, text) = get_text(&s, Some(&admin), all).await;
        assert_eq!(
            (status, kind.as_str()),
            (200, "text/csv; charset=utf-8"),
            "{text}"
        );
        assert!(
            disposition.starts_with("attachment") && disposition.contains("articles.csv"),
            "{disposition}"
        );
        let lines: Vec<&str> = text.split_terminator("\r\n").collect();
        assert_eq!((lines.len(), lines[0]), (7, "id,title,views"), "{text}");
        let drafts = "/export/articles?fields=title&filter[status][_eq]=draft";
        assert_eq!(
            get_text(&s, Some(&admin), drafts)
                .await
                .3
                .split_terminator("\r\n")
                .count(),
            3
        );
        // The anonymous role reads the authors' names, not their emails (the demo's column grants).
        let (status, _, _, text) = get_text(&s, None, "/export/authors").await;
        assert_eq!(status, 200, "{text}");
        assert!(
            text.starts_with("id,") && !text.lines().next().unwrap_or("").contains("email"),
            "{text}"
        );
        assert_eq!(
            get_text(&s, None, "/export/authors?fields=email").await.0,
            403
        );
        let (_, _, _, named) = get_text(&s, None, "/export/authors?fields=name,email").await;
        assert_eq!(
            named.split_terminator("\r\n").next(),
            Some("name"),
            "{named}"
        );
        let unknown = get_text(&s, Some(&admin), "/export/articles?format=sheet").await;
        assert_eq!(unknown.0, 400, "{}", unknown.3);
        let by_relation = get_text(&s, Some(&admin), "/export/articles?sort=author.name").await;
        assert_eq!(by_relation.0, 400, "{}", by_relation.3);
        // A wildcard into a related item would be a column of a literal `*`, empty in every row: it is refused.
        for wild in ["author.*", "*.*", "id,author.*.name"] {
            let refused =
                get_text(&s, Some(&admin), &format!("/export/articles?fields={wild}")).await;
            assert_eq!(refused.0, 400, "{wild}: {}", refused.3);
            assert!(refused.3.contains("author.name"), "{wild}: {}", refused.3);
        }
    })
    .await;
}

#[tokio::test]
async fn an_export_larger_than_a_batch_has_every_row_once_in_order() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let rows = BATCH as usize * 2 + 3;
        let many: Vec<Value> = (0..rows)
            .map(|i| json!({"title": format!("Bulk {i}"), "views": i % 7}))
            .collect();
        let made = send(
            &s,
            "POST",
            "/items/articles",
            Some(&admin),
            Value::Array(many),
        )
        .await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        let uri = "/export/articles?fields=id,views&sort=-views&filter[title][_starts_with]=Bulk";
        let (status, _, _, text) = get_text(&s, Some(&admin), uri).await;
        assert_eq!(status, 200);
        let lines: Vec<&str> = text.split_terminator("\r\n").skip(1).collect();
        assert_eq!(lines.len(), rows, "every row, over three batches");
        let read: Vec<(i64, i64)> = lines
            .iter()
            .filter_map(|l| l.split_once(','))
            .map(|(id, views)| (views.parse().unwrap_or(-1), id.parse().unwrap_or(-1)))
            .collect();
        let mut sorted = read.clone();
        sorted.sort_by_key(|(views, id)| (-views, *id));
        assert_eq!(read, sorted, "views largest first, then the key");
        estimate_follows_the_filter(&env, &s, &admin).await;
    })
    .await;
}

/// `count=estimate` on the table of `an_export_larger_than_a_batch…` once it is analysed: close to `matching`, with and without a
/// filter, so an estimate that left out the filter (or answered 0) fails. The table there already holds the 2,003 rows it needs.
async fn estimate_follows_the_filter(env: &headla_testkit::Env, s: &Services, admin: &str) {
    let analyse = format!("ANALYZE \"{}\".articles", env.schema);
    sqlx::query(sqlx::AssertSqlSafe(analyse))
        .execute(&env.db.pool)
        .await
        .unwrap();
    let (all, all_matching) = counts(s, admin, "").await;
    let (zero, zero_matching) = counts(s, admin, "&filter[views][_eq]=0").await;
    assert!(
        all_matching > 2000 && (zero_matching - 287).abs() <= 6,
        "{all_matching} {zero_matching}"
    );
    for (estimate, matching) in [(all, all_matching), (zero, zero_matching)] {
        assert!(
            (estimate - matching).abs() * 5 <= matching,
            "estimate {estimate}, matching {matching}"
        );
    }
    estimate_follows_the_row_policy(s, admin, (all_matching, zero_matching)).await;
}

/// The estimate and the exact count of the articles `filter` finds, as the caller of `token` counts them.
async fn counts(s: &Services, token: &str, filter: &str) -> (i64, i64) {
    let uri = format!("/items/articles?fields=id&limit=1&count=estimate,matching{filter}");
    let a = send(s, "GET", &uri, Some(token), Value::Null).await;
    let n = |k: &str| a.body["count"][k].as_i64().unwrap_or(-1);
    (n("estimate"), n("matching"))
}

/// The estimate is planned as the caller: a role whose row policy reads only the articles with no views gets an estimate of
/// those, not of the whole table (#525 review). Part of `estimate_follows_the_filter`, the closest test, whose analysed table it reads.
async fn estimate_follows_the_row_policy(s: &Services, admin: &str, (all, zero): (i64, i64)) {
    let made = send(
        s,
        "POST",
        "/roles",
        Some(admin),
        json!({"name": "No views"}),
    )
    .await;
    let role = made.body["data"]["id"].clone();
    let grant =
        json!({"role": role, "collection": "articles", "privilege": "select", "effect": "allow"});
    let policy = json!({"role": role, "collection": "articles", "privilege": "select", "name": "no views",
        "using": {"views": {"_eq": 0}}});
    for (path, body) in [("/permissions", grant), ("/policies", policy)] {
        let r = send(s, "POST", path, Some(admin), body).await;
        assert!(r.status < 300, "{path}: {:?}", r.body);
    }
    let (email, pw) = ("no-views@example.com", "a reader of quiet articles 5182");
    let new = json!({"email": email, "password": pw, "roles": [role]});
    assert_eq!(
        send(s, "POST", "/users", Some(admin), new).await.status,
        200
    );
    let reader = access_token(s, email, pw).await;
    let (estimate, matching) = counts(s, &reader, "").await;
    // The articles with no views, and the few published ones every person reads (the demo's policy for everyone).
    assert!(
        (zero..zero + 10).contains(&matching),
        "the policy lets the role count only the articles with no views: {matching}, {zero} with no views"
    );
    // The planner reads a row policy with a rough selectivity (49 for 292 readable rows when this was written): the estimate
    // follows the policy, far below the whole table, but less closely than it follows a filter.
    assert!(
        estimate > 0 && estimate * 3 < all,
        "estimate {estimate} under the policy, {matching} readable, {all} in the table"
    );
}
