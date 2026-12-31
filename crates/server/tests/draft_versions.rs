//! What is published is what the person who publishes has seen (issue #1853): a draft has a version, a publish and a scheduled publish name the
//! version they are for, and a draft that somebody changed meanwhile does not go live.
//!
//! The closest test is `a_draft_leaves_the_served_item_alone_until_it_is_published` in `revisions_http.rs`: one person saves and publishes there.
//! It cannot be extended: that file is at the length limit, and here a second person changes the draft in between.

mod common;

use common::api::ok;
use common::{access_token, send, Services};
use headla_testkit::{with_env, Env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// An article of the demo author, so the author and the administrator may both change its draft.
const ITEM: &str = "/items/articles/1";
const WHEN: &str = "2030-06-01T09:00:00Z";

/// The administrator, who publishes, and the author, who changes the draft.
async fn people(env: &Env) -> (Services, String, String) {
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
    let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
    (s, admin, author)
}

/// `who` saves `title` in the draft; its version by then.
async fn saved(s: &Services, who: &str, title: &str) -> i64 {
    let body = json!({ "title": title });
    let draft = ok(s, "PATCH", &format!("{ITEM}/draft"), who, body).await;
    let read = ok(s, "GET", &format!("{ITEM}/draft"), who, Value::Null).await;
    assert_eq!(draft["version"], read["version"]);
    draft["version"].as_i64().expect("the draft has a version")
}

async fn title(s: &Services, who: &str) -> Value {
    ok(s, "GET", ITEM, who, Value::Null).await["title"].clone()
}

/// The status, the field of the first error and the words of a refusal.
async fn refused(s: &Services, who: &str, to: &str, body: Value) -> (u16, Value, String) {
    let a = send(s, "POST", &format!("{ITEM}/{to}"), Some(who), body).await;
    let said = a.body["detail"].as_str().unwrap_or_default().to_string();
    (a.status, a.body["errors"][0]["field"].clone(), said)
}

#[tokio::test]
async fn a_publish_names_the_version_that_was_seen_and_an_older_one_writes_nothing() {
    with_env(true, |env| async move {
        let (s, admin, author) = people(&env).await;
        let live = title(&s, &admin).await;
        let seen = saved(&s, &admin, "Seen").await;
        let now = saved(&s, &author, "Never seen").await;
        assert!(now > seen, "{seen}, {now}");
        for body in [Value::Null, json!({}), json!({"version": "x"})] {
            assert_eq!(refused(&s, &admin, "publish", body).await.0, 400);
        }
        let (status, _, said) = refused(&s, &admin, "publish", json!({"version": seen})).await;
        assert_eq!(status, 409, "{said}");
        assert!(said.contains("The draft was changed"), "{said}");
        assert_eq!(title(&s, &admin).await, live, "nothing was written");
        let done = ok(
            &s,
            "POST",
            &format!("{ITEM}/publish"),
            &admin,
            json!({"version": now}),
        )
        .await;
        assert_eq!(done["title"], "Never seen");
        // A draft made after that never has a version that somebody saw before.
        assert!(saved(&s, &author, "Another").await > now);
        let old = refused(&s, &admin, "publish", json!({"version": now})).await;
        assert_eq!(old.0, 409);
    })
    .await;
}

/// Closest test: the one above, where nobody has presets, so a save puts nothing into the draft but what was sent.
#[tokio::test]
async fn a_save_names_the_fields_its_presets_filled_in_and_no_field_that_somebody_else_sent() {
    with_env(true, |env| async move {
        let (s, admin, author) = people(&env).await;
        let grant = json!({"role": "author", "collection": "articles", "privilege": "update", "effect": "allow", "columns": ["title"], "presets": {"status": "archived"}});
        ok(&s, "POST", "/permissions", &admin, grant).await;
        let path = format!("{ITEM}/draft");
        let title = json!({"title": "Mine"});
        let filled = ok(&s, "PATCH", &path, &author, title.clone()).await;
        assert_eq!(filled["presets"], json!(["status"]), "{filled}");
        assert_eq!(filled["data"], json!({"title": "Mine", "status": "archived"}));
        // Issue #1936: a save also names the version it was added to, so who saved can tell whether somebody else saved in between.
        assert_eq!(filled["previous_version"], Value::Null, "no draft was there");
        let read = ok(&s, "GET", &path, &author, Value::Null).await;
        let only_saved = ["presets", "previous_version"].map(|key| read.get(key));
        assert_eq!(only_saved, [None, None], "only a save says it");
        // Somebody else sends that very field: the next save of the author leaves it as it is, and does not claim it.
        let sent = json!({"status": "published"});
        let sent = ok(&s, "PATCH", &path, &admin, sent).await;
        assert_eq!(sent["presets"], json!([]));
        assert_eq!(sent["previous_version"], filled["version"]);
        let again = ok(&s, "PATCH", &path, &author, title).await;
        assert_eq!(again["presets"], json!([]), "{again}");
        assert_eq!(again["data"]["status"], "published");
        assert_eq!(again["previous_version"], sent["version"]);
    })
    .await;
}

/// The time of the scheduled publish has come: how it ended.
async fn ran(env: &Env, s: &Services, who: &str) -> (Value, Value) {
    let due =
        "UPDATE headla_schedules SET run_at = now() - interval '1 minute' WHERE state = 'pending'";
    sqlx::query(due).execute(&env.db.pool).await.unwrap();
    assert_eq!(s.revisions.run_due().await, Ok(1));
    let all = ok(s, "GET", &format!("{ITEM}/schedules"), who, Value::Null).await;
    let newest = all
        .as_array()
        .and_then(|a| a.iter().max_by_key(|s| s["id"].as_i64()));
    let newest = newest.expect("a schedule");
    (newest["state"].clone(), newest["error"].clone())
}

#[tokio::test]
async fn a_scheduled_publish_is_for_the_version_it_was_set_for() {
    with_env(true, |env| async move {
        let (s, admin, author) = people(&env).await;
        let live = title(&s, &admin).await;
        let publish = |version: Value| json!({"run_at": WHEN, "action": "publish", "draft_version": version});
        let schedules = format!("{ITEM}/schedules");
        let old = saved(&s, &author, "First").await;
        let seen = saved(&s, &author, "Seen").await;
        let none = refused(&s, &admin, "schedules", publish(Value::Null)).await;
        assert_eq!((none.0, none.1), (400, json!("draft_version")));
        assert_eq!(refused(&s, &admin, "schedules", publish(json!(old))).await.0, 409);
        let change = json!({"run_at": WHEN, "action": "change", "changes": {"title": "x"}, "draft_version": seen});
        let change = refused(&s, &admin, "schedules", change).await;
        assert_eq!((change.0, change.1), (400, json!("draft_version")));

        let set = ok(&s, "POST", &schedules, &admin, publish(json!(seen))).await;
        assert_eq!(set["draft_version"], json!(seen));
        let now = saved(&s, &author, "Never seen").await;
        let changed = json!("The draft was changed after this was scheduled.");
        assert_eq!(ran(&env, &s, &admin).await, (json!("failed"), changed.clone()));
        assert_eq!(title(&s, &admin).await, live, "the item is as it was");
        let draft = ok(&s, "GET", &format!("{ITEM}/draft"), &admin, Value::Null).await;
        assert_eq!((&draft["version"], &draft["data"]["title"]), (&json!(now), &json!("Never seen")));

        ok(&s, "POST", &schedules, &admin, publish(json!(now))).await;
        assert_eq!(ran(&env, &s, &admin).await, (json!("done"), Value::Null));
        assert_eq!(title(&s, &admin).await, "Never seen");

        // A draft that is gone by then ends the schedule in the same words.
        let version = saved(&s, &author, "Gone").await;
        ok(&s, "POST", &schedules, &admin, publish(json!(version))).await;
        let gone = send(&s, "DELETE", &format!("{ITEM}/draft"), Some(&author), Value::Null).await;
        assert_eq!(gone.status, 204);
        assert_eq!(ran(&env, &s, &admin).await, (json!("failed"), changed));
    })
    .await;
}
