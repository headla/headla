//! Every route that names an item by its key works for a caller who may use the collection, and refuses a caller without a right to it before
//! the key or the body is read (issue #1376). The table of `crates/server/tests/object_ids.table` tries the same with other people's objects.
//!
//! The closest test is `the_update_and_delete_rights_land_in_their_own_fields` in `item_rights.rs`: it reads one route, and this walks one
//! item through its drafts, versions and schedules, where each step needs the one before it. The merge gate runs only the tests of the crate
//! it changes, so the test of `crates/server` does not prove these handlers.

mod common;

use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};

/// The routes of the item `id`, in an order in which each one works: (method, address, body, status).
fn walk(id: &str) -> Vec<(&'static str, String, Value, u16)> {
    let at = |rest: &str| format!("/items/codes/{id}{rest}");
    let title = |t: &str| json!({ "title": t });
    let change = json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"title": "Later"}});
    vec![
        ("GET", at(""), Value::Null, 200),
        ("PATCH", at(""), title("Changed"), 200),
        ("PATCH", at("/draft"), title("Draft"), 200),
        ("GET", at("/draft"), Value::Null, 200),
        ("POST", at("/publish"), json!({"version": 1}), 200),
        ("PATCH", at("/draft"), title("Draft"), 200),
        ("DELETE", at("/draft"), Value::Null, 204),
        ("GET", at("/revisions"), Value::Null, 200),
        ("GET", at("/revisions/1"), Value::Null, 200),
        ("POST", at("/revisions/1/restore"), Value::Null, 200),
        ("POST", at("/schedules"), change, 200),
        ("GET", at("/schedules"), Value::Null, 200),
        ("DELETE", at("/schedules/1"), Value::Null, 204),
        (
            "PATCH",
            "/items/codes".into(),
            json!({"keys": [id], "data": {"title": "Again"}}),
            200,
        ),
        ("DELETE", at(""), Value::Null, 204),
    ]
}

#[tokio::test]
async fn an_item_is_reached_by_its_key_and_a_caller_without_a_right_is_refused_before_it_is_read() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let author = common::sign_in(&app, "author@example.com", AUTHOR_PW).await;
        let send = |who: &str, method: &'static str, uri: String, body: Value| {
            let (app, who) = (app.clone(), who.to_string());
            let body = if body.is_null() { String::new() } else { body.to_string() };
            async move { common::send(&app, method, &uri, Some(&who), &body).await }
        };
        let codes = json!({"collection": "codes", "meta": {"id_type": "number"}, "fields": [{"field": "title", "type": "string"}]});
        let made = send(&admin, "POST", "/collections".into(), codes).await;
        assert_eq!(made.0, 200, "{}", made.1);
        for _ in 0..2 {
            let made = send(&admin, "POST", "/items/codes".into(), json!({"title": "New"})).await;
            assert_eq!(made.0, 200, "{}", made.1);
        }
        for (method, uri, body, status) in walk("1") {
            let (got, answer) = send(&admin, method, uri.clone(), body).await;
            assert_eq!(got, status, "{method} {uri}: {answer}");
        }
        // A list answers with its items in its own order, and one that is refused changes none of them (issue #1446).
        let all = || "/items/codes".to_string();
        let (_, made) = send(&admin, "POST", all(), json!([{"title": "C"}, {"title": "D"}])).await;
        assert_eq!(made["data"], json!([{"id": 3, "title": "C"}, {"id": 4, "title": "D"}]));
        // A list of new items that is refused makes none of them (issue #1556).
        let (got, answer) = send(&admin, "POST", all(), json!([{"title": "E"}, {"nope": 1}])).await;
        assert_eq!(got, 400, "{answer}");
        let (_, there) = send(&admin, "GET", all(), Value::Null).await;
        assert_eq!(there["data"].as_array().map(Vec::len), Some(3), "{there}");
        let list = json!([{"id": 4, "title": "Four"}, {"id": "3", "title": "Three"}]);
        let (_, changed) = send(&admin, "PATCH", all(), list).await;
        let items = json!([{"id": 4, "title": "Four"}, {"id": 3, "title": "Three"}]);
        assert_eq!(changed["data"], items);
        let refused = json!({"keys": [3, 999], "data": {"title": "Refused"}});
        for (method, body) in [("PATCH", refused), ("DELETE", json!({"keys": ["3", 999]})), ("DELETE", json!([3, true]))] {
            let (got, answer) = send(&admin, method, all(), body).await;
            assert!([400, 404].contains(&got), "{method}: {answer}");
        }
        let (_, left) = send(&admin, "GET", "/items/codes/3".into(), Value::Null).await;
        assert_eq!(left["data"]["title"], "Three");
        let gone = send(&admin, "DELETE", "/items/codes".into(), json!([2])).await;
        assert_eq!(gone.0, 204, "{}", gone.1);
        // The author holds no right to the collection: a key of another kind and an empty list are refused like a good key.
        let hidden = [walk("no-key"), walk("1")].concat();
        for (method, uri, body, _) in hidden {
            let (got, answer) = send(&author, method, uri.clone(), body).await;
            assert_eq!(got, 403, "{method} {uri}: {answer}");
        }
        for (method, body) in [("PATCH", json!([])), ("DELETE", json!([]))] {
            let refused = send(&author, method, "/items/codes".into(), body).await;
            assert_eq!(refused.0, 403, "{method}: {}", refused.1);
        }
    })
    .await;
}

/// Issue #1648: the list is stored when its items are read for the answer, so a read that fails must not make the answer shorter: the
/// caller would send the list again and make the items twice.
///
/// The closest test is `an_item_is_reached_by_its_key_and_a_caller_without_a_right_is_refused_before_it_is_read` above. It cannot be
/// extended: its reads always work, and here they fail from a chosen one on.
#[tokio::test]
async fn a_list_that_is_stored_names_every_item_also_when_the_database_stops_answering() {
    with_env(true, |env| async move {
        let (services, reads) = env.services_with_failing_reads();
        let app = common::app_over(std::sync::Arc::new(services));
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let new = json!([{"title": "One"}, {"title": "Two"}]).to_string();
        let uri = "/items/articles?fields=id,title";
        let mut only_keys = 0;
        // The first reads belong to the sign-in and the write; one read later in each round, until none of the request fails.
        for working in 0..50 {
            reads.fail(working, usize::MAX);
            let (status, made) = common::send(&app, "POST", uri, Some(&admin), &new).await;
            let failed = reads.left() < usize::MAX;
            reads.fail(0, 0);
            if status == 200 {
                let items = made["data"].as_array().cloned().unwrap_or_default();
                assert_eq!(items.len(), 2, "{working}: {made}");
                assert!(items.iter().all(|item| item["id"].is_i64()), "{made}");
                assert_ne!(items[0]["id"], items[1]["id"]);
                only_keys += usize::from(items.iter().all(|item| item.get("title").is_none()));
            }
            if !failed {
                assert_eq!(status, 200, "{made}");
                assert_eq!(made["data"][1]["title"], "Two");
                assert!(only_keys > 0, "no round failed after the list was stored");
                return;
            }
        }
        panic!("the request still reads after 50 rounds");
    })
    .await;
}
