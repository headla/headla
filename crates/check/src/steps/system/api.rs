//! The REST API through real HTTP routing: login, filters, relations, counts,
//! aggregates, refusals, casbin role checks, CORS and the admin route.

use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::json;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("api", 510)];

const SELF_TEST_ARTICLE: &str = "/items/articles?filter[slug][_eq]=self-test-article";
const TOP_PUBLISHED: &str = "/items/articles?filter={\"status\":{\"_eq\":\"published\"}}&sort=-views&fields=title,author.name&limit=1&count=matching";

fn rows(r: &crate::target::Response) -> Option<usize> {
    r.data().as_array().map(|a| a.len())
}

/// The admin finds the draft made in the browser; anonymous callers don't.
async fn drafts(t: &Target, tok: Option<&str>, fails: &mut Vec<String>) {
    let own = t
        .call(Request::new("GET", SELF_TEST_ARTICLE).token(tok))
        .await;
    if rows(&own).unwrap_or(0) != 1 {
        fails.push("admin filter did not find the article created in the admin".into());
    }
    let public = t.call(Request::new("GET", SELF_TEST_ARTICLE)).await;
    if rows(&public).unwrap_or(99) != 0 {
        fails.push("the public role saw a draft".into());
    }
}

/// Filters, relational fields, meta and aggregates. Returns (top author, count).
async fn queries(t: &Target, tok: Option<&str>, fails: &mut Vec<String>) -> (String, i64) {
    drafts(t, tok, fails).await;
    let top = t.call(Request::new("GET", TOP_PUBLISHED)).await;
    let author = top
        .data()
        .pointer("/0/author/name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let fc = top
        .body
        .as_ref()
        .and_then(|b| b.pointer("/count/matching"))
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if author.is_empty() || fc != 3 {
        fails.push(format!(
            "published query gave author \"{author}\", count.matching {fc}"
        ));
    }
    let agg = Request::new(
        "GET",
        "/items/articles?aggregate[count]=*&aggregate[sum]=views",
    )
    .token(tok);
    let count = t
        .call(agg)
        .await
        .data()
        .pointer("/0/count")
        .and_then(|v| v.as_i64())
        .unwrap_or(-1);
    if count != 7 {
        fails.push(format!("aggregate count {count}"));
    }
    (author, count)
}

/// How many items match a filter (`count=matching`), and how many there are (`count=all`), as the admin asks.
async fn matching(t: &Target, tok: Option<&str>, filter: &str) -> (i64, i64) {
    let path = format!("/items/articles?fields=id&limit=1&count=all,matching&{filter}");
    let r = t.call(Request::new("GET", &path).token(tok)).await;
    let n = |key: &str| {
        r.body
            .as_ref()
            .and_then(|b| b.pointer(key))
            .and_then(|v| v.as_i64())
            .unwrap_or(-1)
    };
    (n("/count/matching"), n("/count/all"))
}

/// Headla's own names (issue #226): an operator and its opposite split the items between them, the counts are `count.all` and
/// `count.matching`, the model is exported from `/model/export`, and the message of a refusal is in Headla's words.
async fn names(t: &Target, tok: Option<&str>, fails: &mut Vec<String>) {
    for (yes, no) in [
        ("filter[status][_in]=draft", "filter[status][_not_in]=draft"),
        (
            "filter[published_on][_is_null]=true",
            "filter[published_on][_not_null]=true",
        ),
        (
            "filter[title][_contains]=a",
            "filter[title][_not_contains]=a",
        ),
    ] {
        let ((a, all), (b, _)) = (matching(t, tok, yes).await, matching(t, tok, no).await);
        if a < 0 || a + b != all {
            fails.push(format!("{yes} found {a} and its opposite {b} of {all}"));
        }
    }
    let any_case = matching(t, tok, "filter[status][_eq_any_case]=DRAFT")
        .await
        .0;
    let exact = matching(t, tok, "filter[status][_eq]=draft").await.0;
    if any_case != exact || exact < 0 {
        fails.push(format!("_eq_any_case found {any_case}, _eq found {exact}"));
    }
    let export = t
        .call(Request::new("GET", "/model/export").token(tok))
        .await;
    if export.status != 200 || export.data().pointer("/collections/0").is_none() {
        fails.push(format!("/model/export answered {}", export.status));
    }
    let refused = t.call(Request::new("GET", "/model/export")).await;
    let said = refused
        .body
        .as_ref()
        .and_then(|b| b["detail"].as_str())
        .unwrap_or("")
        .to_string();
    if refused.status != 403 || said != "Your role can't do this." {
        fails.push(format!(
            "an anonymous export answered {} \"{said}\"",
            refused.status
        ));
    }
}

/// 403 for an anonymous delete, 401 for a bad token, 400 for a parameter, or a key in the JSON of one, that is given twice.
async fn refusals(t: &Target, fails: &mut Vec<String>) {
    if t.call(Request::new("DELETE", "/items/articles/1"))
        .await
        .status
        != 403
    {
        fails.push("public delete was not refused".into());
    }
    let bad = t
        .call(Request::new("GET", "/users/me").token(Some("not-a-token")))
        .await;
    if bad.status != 401 {
        fails.push("a bad token was not refused".into());
    }
    let twice = Request::new("GET", "/items/articles?limit=1&limit=2");
    if t.call(twice).await.status != 400 {
        fails.push("a second limit was not refused".into());
    }
    let key = "/items/articles?filter=%7B%22id%22:%7B%22_eq%22:1,%22_eq%22:2%7D%7D";
    if t.call(Request::new("GET", key)).await.status != 400 {
        fails.push("a second key in a JSON filter was not refused".into());
    }
}

/// casbin: the editor may write articles but not change the schema or see users.
async fn editor(t: &Target, fails: &mut Vec<String>) -> Option<String> {
    let e = t.login("editor@example.com", crate::password::demo()).await;
    let tok = e.as_deref();
    let made = t
        .call(
            Request::new("POST", "/items/articles")
                .token(tok)
                .body(json!({"title": "Editor note", "slug": "editor-note"})),
        )
        .await;
    let schema = t
        .call(
            Request::new("POST", "/collections")
                .token(tok)
                .body(json!({"collection": "nope"})),
        )
        .await;
    let users = t.call(Request::new("GET", "/users").token(tok)).await;
    if made.status != 200 || schema.status != 403 || users.status != 403 {
        fails.push(format!(
            "editor: create {}, new collection {}, list users {}",
            made.status, schema.status, users.status
        ));
    }
    if let Some(id) = made.data().get("id").and_then(|v| v.as_i64()) {
        let _ = t
            .call(Request::new("DELETE", &format!("/items/articles/{id}")).token(tok))
            .await;
    }
    e
}

/// Routing, CORS and the admin served from the binary.
async fn transport(t: &Target, fails: &mut Vec<String>) {
    let r = t
        .call(Request::new("GET", "/items/articles?fields=title&limit=2"))
        .await;
    if r.status != 200 || r.cors != "*" || !r.text.contains("\"data\"") {
        fails.push(format!("axum route gave {}, CORS \"{}\"", r.status, r.cors));
    }
    let admin = t.call(Request::new("GET", "/admin/")).await;
    if admin.status != 200 || !admin.text.contains("/admin/boot.js") {
        fails.push(format!("/admin answered {}", admin.status));
    }
    // The page loads the WebAssembly admin from a script file, not inline (the CSP has no
    // `unsafe-inline` for scripts).
    let boot = t.call(Request::new("GET", "/admin/boot.js")).await;
    if boot.status != 200 || !boot.text.contains("headla_admin.js") {
        fails.push(format!("/admin/boot.js answered {}", boot.status));
    }
}

pub async fn check(t: &Target, r: &mut Report) {
    let mut fails = vec![];
    let token = t.admin().await;
    if token.is_none() {
        fails.push("admin login failed".to_string());
    }
    let (author, count) = queries(t, token.as_deref(), &mut fails).await;
    names(t, token.as_deref(), &mut fails).await;
    refusals(t, &mut fails).await;
    editor(t, &mut fails).await;
    transport(t, &mut fails).await;
    r.record_fails("api", &fails, format!("JWT login, filters (bracket and JSON), public row filter hides drafts, relational fields (top author {author}), Headla's own operators, counts and model export, aggregates (count {count}), 403/401 refusals, casbin role checks (editor can write articles, can't add collections or list users), axum + CORS and /admin served from the binary"));
}
