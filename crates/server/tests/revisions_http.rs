//! Revisions, drafts and scheduled changes through the API (issue #26): the history of an item with what each change did, putting a version back,
//! a draft that leaves the served item alone until it is published, a change scheduled and cancelled, and who is refused.

mod common;

use common::api::ok;
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

const ITEM: &str = "/items/articles/2";

async fn title(s: &Services, token: &str) -> Value {
    ok(
        s,
        "GET",
        &format!("{ITEM}?fields=title"),
        token,
        Value::Null,
    )
    .await["title"]
        .clone()
}

/// The versions are paged with `limit` and `offset` or `page`, the parameters the OpenAPI document lists for the route
/// (issue #562): page 2 of one version is the second newest, as `offset=1` is; `page=0` is the first page, as in 0.1.0.
async fn versions_page_like_the_document_says(s: &Services, admin: &str, all: &[Value]) {
    let second = &all[1]["version"];
    for query in ["limit=1&page=2", "limit=1&offset=1"] {
        let uri = format!("{ITEM}/revisions?{query}");
        let page = ok(s, "GET", &uri, admin, Value::Null).await;
        assert_eq!(page.as_array().map(Vec::len), Some(1), "{query}");
        assert_eq!(&page[0]["version"], second, "{query}");
    }
    let uri = format!("{ITEM}/revisions?limit=1&page=0");
    let first = send(s, "GET", &uri, Some(admin), Value::Null).await;
    // The whole answer (issue #1242): an empty list or an error body is not the first page.
    assert_eq!(
        (first.status, first.body),
        (200, json!({"data": [all[0].clone()]}))
    );
    // Issue #770: a page whose offset does not fit is a 400, not a panic or a wrapped offset.
    let uri = format!("{ITEM}/revisions?page=9223372036854775807&limit=1000");
    let huge = send(s, "GET", &uri, Some(admin), Value::Null).await;
    assert_eq!(
        (huge.status, huge.body["code"].clone()),
        (400, json!("INVALID_QUERY_PARAMETER")),
        "{:?}",
        huge.body
    );
}

#[tokio::test]
async fn the_history_of_an_item_shows_each_change_and_a_version_is_put_back() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let first = title(&s, &admin).await;
        for name in ["Second", "Third"] {
            ok(&s, "PATCH", ITEM, &admin, json!({"title": name})).await;
        }
        let list = ok(&s, "GET", &format!("{ITEM}/revisions"), &admin, Value::Null).await;
        let list = list.as_array().unwrap();
        assert_eq!(
            (
                list[0]["after"]["title"].clone(),
                list[0]["before"]["title"].clone()
            ),
            (json!("Third"), json!("Second"))
        );
        assert!(
            list[0]["version"].as_i64() > list[1]["version"].as_i64()
                && list[0]["user"].is_string()
        );
        versions_page_like_the_document_says(&s, &admin, list).await;
        let one = ok(
            &s,
            "GET",
            &format!("{ITEM}/revisions/1"),
            &admin,
            Value::Null,
        )
        .await;
        assert_eq!(
            (one["version"].clone(), one["data"]["title"].clone()),
            (json!(1), first.clone())
        );
        let restored = ok(
            &s,
            "POST",
            &format!("{ITEM}/revisions/1/restore"),
            &admin,
            Value::Null,
        )
        .await;
        assert_eq!(restored["title"], first);
        assert_eq!(title(&s, &admin).await, first);
        for bad in ["/revisions/999", "/revisions/abc"] {
            assert_eq!(
                send(
                    &s,
                    "GET",
                    &format!("{ITEM}{bad}"),
                    Some(&admin),
                    Value::Null
                )
                .await
                .status,
                404,
                "{bad}"
            );
        }
    })
    .await;
}

async fn draft_url() -> String {
    format!("{ITEM}/draft")
}

/// A draft is saved: it holds the fields, the item the API serves is as it was, and a field the item does not have is refused.
async fn saved_not_live(s: &Services, admin: &str) {
    let live = title(s, admin).await;
    let url = draft_url().await;
    assert_eq!(ok(s, "GET", &url, admin, Value::Null).await, Value::Null);
    let saved = ok(s, "PATCH", &url, admin, json!({"title": "Coming soon"})).await;
    let said = (saved["data"].clone(), saved["user"].is_string());
    assert_eq!(said, (json!({"title": "Coming soon"}), true));
    assert_eq!(
        title(s, admin).await,
        live,
        "the API serves the item as it was"
    );
    let read = ok(s, "GET", &url, admin, Value::Null).await;
    assert_eq!(read["data"]["title"], "Coming soon");
    let refused = send(s, "PATCH", &url, Some(admin), json!({"nope": 1})).await;
    assert_eq!(refused.status, 400, "{:?}", refused.body);
}

/// The draft is published: the item has it, the draft is gone, and a second publish or discard finds none.
async fn published_then_gone(s: &Services, admin: &str) {
    let url = draft_url().await;
    let draft = ok(s, "GET", &url, admin, Value::Null).await;
    let seen = json!({"version": draft["version"]});
    let publish = format!("{ITEM}/publish");
    let published = ok(s, "POST", &publish, admin, seen.clone()).await;
    assert_eq!(published["title"], "Coming soon");
    assert_eq!(ok(s, "GET", &url, admin, Value::Null).await, Value::Null);
    let again = send(s, "POST", &publish, Some(admin), seen).await;
    assert_eq!(again.status, 404);
    assert_eq!(
        send(s, "DELETE", &url, Some(admin), Value::Null)
            .await
            .status,
        404
    );
}

#[tokio::test]
async fn a_draft_leaves_the_served_item_alone_until_it_is_published() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        saved_not_live(&s, &admin).await;
        published_then_gone(&s, &admin).await;
    })
    .await;
}

#[tokio::test]
async fn a_change_is_scheduled_listed_and_cancelled_and_a_bad_time_is_refused() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let url = format!("{ITEM}/schedules");
        let body = json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"status": "archived"}});
        let made = ok(&s, "POST", &url, &admin, body).await;
        assert_eq!((made["state"].clone(), made["changes"].clone()), (json!("pending"), json!({"status": "archived"})));
        let list = ok(&s, "GET", &url, &admin, Value::Null).await;
        assert_eq!(list.as_array().map(Vec::len), Some(1));
        for (bad, field) in [
            (json!({"run_at": "2001-01-01T00:00:00Z", "action": "change", "changes": {"status": "x"}}), "run_at"),
            (json!({"run_at": "tomorrow", "action": "change", "changes": {"status": "x"}}), "run_at"),
            (json!({"run_at": "2030-06-01T09:00:00Z", "action": "explode"}), "action"),
            (json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"id": 9}}), "changes"),
        ] {
            let a = send(&s, "POST", &url, Some(&admin), bad).await;
            assert_eq!((a.status, a.body["errors"][0]["field"].clone()), (400, json!(field)), "{:?}", a.body);
        }
        let no_draft = send(&s, "POST", &url, Some(&admin), json!({"run_at": "2030-06-01T09:00:00Z", "action": "publish"})).await;
        assert_eq!(no_draft.status, 409, "{:?}", no_draft.body);
        let gone = format!("{url}/{}", made["id"]);
        assert_eq!(send(&s, "DELETE", &gone, Some(&admin), Value::Null).await.status, 204);
        assert_eq!(send(&s, "DELETE", &gone, Some(&admin), Value::Null).await.status, 404);
    })
    .await;
}

/// Each of the ten routes about the changes of the item at `item` (issue #1465), with a body it accepts.
fn routes_of(item: &str) -> Vec<(&'static str, String, Value)> {
    let when =
        json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"views": 1}});
    [
        ("GET", "/draft", Value::Null),
        ("PATCH", "/draft", json!({"views": 1})),
        ("DELETE", "/draft", Value::Null),
        ("POST", "/publish", json!({"version": 1})),
        ("GET", "/revisions", Value::Null),
        ("GET", "/revisions/1", Value::Null),
        ("POST", "/revisions/1/restore", Value::Null),
        ("GET", "/schedules", Value::Null),
        ("POST", "/schedules", when),
        ("DELETE", "/schedules/1", Value::Null),
    ]
    .map(|(method, path, body)| (method, format!("{item}{path}"), body))
    .into()
}

/// The status and the body of what `method uri` answers the caller of `token`, without the address, which names the item asked for.
async fn said(
    s: &Services,
    token: &str,
    (method, uri, body): (&str, String, Value),
) -> (u16, Value) {
    let mut a = send(s, method, &uri, Some(token), body).await;
    let address = a.body.as_object_mut().and_then(|b| b.remove("instance"));
    assert_eq!(address, Some(json!(uri)), "{method}");
    (a.status, a.body)
}

/// The author reads article 2, which is published and somebody else's, and may not change it: every route about its changes gives the
/// refusal of a change of the item, whole, so it says nothing of the draft, the versions and the schedule that are there. Article 3, a
/// draft of somebody else, is hidden from the author and answers like an article that does not exist.
async fn the_author_is_told_why(s: &Services, admin: &str, author: &str) {
    for (method, uri, body) in routes_of(ITEM) {
        // The draft stays, so it is not published here.
        if body.is_object() && !uri.ends_with("/publish") {
            ok(s, method, &uri, admin, body).await;
        }
    }
    let refused = said(s, author, ("PATCH", ITEM.into(), json!({"title": "Taken"}))).await;
    let reason =
        "Not allowed by the row policies: your role may change only articles that are yours.";
    assert_eq!((refused.0, &refused.1["detail"]), (403, &json!(reason)));
    for route in routes_of(ITEM) {
        let name = format!("{} {}", route.0, route.1);
        assert_eq!(said(s, author, route).await, refused, "{name}");
    }
    let missing = routes_of("/items/articles/99999");
    for (hidden, missing) in routes_of("/items/articles/3").into_iter().zip(missing) {
        let name = format!("{} {}", hidden.0, hidden.1);
        let told = said(s, author, hidden).await;
        assert_eq!(
            (told.0, &told.1["detail"]),
            (404, &json!("Item not found.")),
            "{name}"
        );
        assert_eq!(told, said(s, author, missing).await, "{name}");
    }
}

#[tokio::test]
async fn a_visitor_and_a_person_who_may_not_change_the_item_see_none_of_it() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
        ok(&s, "PATCH", ITEM, &admin, json!({"title": "Changed once"})).await;
        for path in ["/revisions", "/revisions/1", "/draft", "/schedules"] {
            let visitor = send(&s, "GET", &format!("{ITEM}{path}"), None, Value::Null).await;
            assert_eq!(visitor.status, 403, "{path}");
        }
        let when = json!({"run_at": "2030-06-01T09:00:00Z", "action": "publish"});
        let writes = [
            ("PATCH", "/draft", json!({"title": "x"})),
            ("POST", "/publish", json!({"version": 1})),
            ("POST", "/revisions/1/restore", Value::Null),
            ("POST", "/schedules", when),
        ];
        for (method, path, body) in writes {
            let visitor = send(&s, method, &format!("{ITEM}{path}"), None, body).await;
            assert_eq!(visitor.status, 403, "{method} {path}");
        }
        the_author_is_told_why(&s, &admin, &author).await;
    })
    .await;
}
