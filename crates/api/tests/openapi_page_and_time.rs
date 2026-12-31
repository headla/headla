//! Two things the OpenAPI document says that the handlers must keep (issue #1357): what `limit` of -1 and 0 do on the routes that
//! page without the items query's filters, and which moments a schedule's `run_at` takes.
//!
//! Closest tests: `every_route_that_pages_describes_the_page_and_the_limit_as_they_are_read` (the `limit` and `page` of every
//! route that pages) and `schedule_actions_are_the_handlers` (the actions of a schedule), both in `openapi_inputs.rs`. That file
//! is at the 300-line limit, so these two checks live beside it and use the same way of reading the document.

mod common;

use headla_api::ApiDoc;
use headla_core::items::revisions::check_schedule;
use headla_testkit::with_env;
use serde_json::{json, Value};
use utoipa::OpenApi;

fn doc() -> Value {
    serde_json::to_value(ApiDoc::openapi()).unwrap_or_default()
}

/// What each route does with a `limit` of -1 and of 0, as the document has to say it: `GET /activity` reads -1 as every entry
/// and 0 as none, `GET /jobs` reads both as its default of 25, and the versions of an item read both as 1 entry.
#[test]
fn the_limit_of_minus_one_and_zero_is_described_for_each_route_that_reads_it_its_own_way() {
    let doc = doc();
    let versions = [
        "/items/{collection}/{id}/revisions",
        "/files/{id}/revisions",
    ];
    for path in ["/activity", "/jobs"].into_iter().chain(versions) {
        let all = doc["paths"][path]["get"]["parameters"].as_array();
        let limit = all.into_iter().flatten().find(|p| p["name"] == "limit");
        let says = limit.and_then(|l| l["description"].as_str());
        let says = says.unwrap_or_default();
        for word in ["-1", "0", "every entry", "25", "1 entry"] {
            assert!(says.contains(word), "{path} says nothing of {word}: {says}");
        }
    }
}

/// How many entries `GET path` answers.
async fn count(app: &axum::Router, token: &str, path: &str) -> usize {
    let (status, body) = common::send(app, "GET", path, Some(token), "").await;
    assert_eq!(status, 200, "{path}: {body}");
    body["data"].as_array().map_or(0, Vec::len)
}

/// The handlers do what the description above says: -1 is every entry and 0 is none on `GET /activity`, both are the default of
/// 25 on `GET /jobs` (read through its limit of 1 only when there is more than one job), and both are 1 entry on the versions.
#[tokio::test]
async fn the_routes_read_a_limit_of_minus_one_and_zero_as_the_document_says() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let item = "/items/articles/2";
        for title in ["Second", "Third", "Fourth"] {
            let body = json!({"title": title}).to_string();
            let (st, v) = common::send(&app, "PATCH", item, Some(&admin), &body).await;
            assert_eq!(st, 200, "{v}");
        }
        let every = count(&app, &admin, "/activity?limit=1000").await;
        assert!(every > 1, "the log has {every} entries");
        assert_eq!(count(&app, &admin, "/activity?limit=-1").await, every);
        assert_eq!(count(&app, &admin, "/activity?limit=0").await, 0);
        let versions = format!("{item}/revisions");
        assert!(count(&app, &admin, &versions).await > 1);
        for limit in ["-1", "0"] {
            let path = format!("{versions}?limit={limit}");
            assert_eq!(count(&app, &admin, &path).await, 1, "{path}");
            let path = format!("/jobs?limit={limit}");
            let plain = count(&app, &admin, "/jobs").await;
            assert_eq!(count(&app, &admin, &path).await, plain, "{path}");
        }
    })
    .await;
}

/// The moments the handler takes are the ones the documented pattern matches: the pattern is read as the endings it lists (there
/// is no regex crate here), and each row is run through `check_schedule` and compared with those endings.
#[test]
fn the_moments_a_schedule_takes_are_the_ones_the_documented_pattern_matches() {
    let doc = doc();
    let schemas = &doc["components"]["schemas"];
    let pattern = schemas["NewSchedule"]["properties"]["run_at"]["pattern"]
        .as_str()
        .unwrap_or_default();
    let ends: Vec<String> = pattern
        .trim_end_matches('$')
        .trim_matches(|c| c == '(' || c == ')')
        .split('|')
        .map(|e| e.replace('\\', ""))
        .collect();
    assert_eq!(ends, ["Z", "+00:00"], "{pattern}");
    for at in [
        "2027-06-01T09:00:00Z",
        "2027-06-01T09:00:00+00:00",
        "2027-06-01T09:00:00+00",
        "2027-06-01T09:00:00+02:00",
        "2027-06-01T09:00:00-03:30",
    ] {
        let body = json!({"run_at": at, "action": "publish"});
        let new = serde_json::from_value(body).expect("the body is a schedule");
        let taken = check_schedule(&new, 1_800_000_000).is_ok();
        assert_eq!(taken, ends.iter().any(|e| at.ends_with(e.as_str())), "{at}");
    }
}
