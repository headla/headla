//! Who may set the base of a role, and what the activity log keeps of it (issue #1198); part of `based_on.rs`, whose helpers it uses.

use super::*;
use headla_testkit::EDITOR_PW;

#[tokio::test]
async fn without_the_roles_privilege_it_is_403() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let lead = format!("/roles/{}", rig.role("lead", None).await);
        let editor = common::sign_in(&rig.app, "editor@example.com", EDITOR_PW).await;
        let set = json!({"based_on": "author"});
        let make = |name: &str, base: Option<&str>| json!({"name": name, "based_on": base});
        let grant = |privilege: &str| json!({"role": "editor", "collection": "headla:roles", "privilege": privilege});
        let status = |method: &'static str, path: &str, body: Value| {
            let (rig, editor, path) = (&rig, &editor, path.to_string());
            async move { rig.call_as(editor, method, &path, body).await.0 }
        };
        assert_eq!(status("PATCH", &lead, set.clone()).await, 403);
        assert_eq!(status("POST", "/roles", make("One", Some("author"))).await, 403);
        // Who may make roles and not change them gives no role a base, as they give it no grant.
        rig.ok("POST", "/permissions", grant("insert")).await;
        assert_eq!(status("PATCH", &lead, set.clone()).await, 403);
        assert_eq!(status("POST", "/roles", make("One", Some("author"))).await, 403);
        assert_eq!(status("POST", "/roles", make("One", None)).await, 200);
        rig.ok("POST", "/permissions", grant("update")).await;
        assert_eq!(status("PATCH", &lead, set).await, 200);
        assert_eq!(status("POST", "/roles", make("Two", Some("author"))).await, 200);
    })
    .await;
}

/// Closest test: `the_changes_are_in_the_activity_log` of `crates/server/tests/access_policies.rs`, whose entries hold no values.
#[tokio::test]
async fn the_change_is_in_the_activity_log() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let id = |role: &str| {
            let (rig, path) = (&rig, format!("/roles/{role}"));
            async move { rig.ok("GET", &path, Value::Null).await["id"].clone() }
        };
        let (author, editor) = (id("author").await, id("editor").await);
        let body = json!({"name": "Lead", "based_on": "author"});
        let lead = rig.ok("POST", "/roles", body).await["id"].clone();
        let path = format!("/roles/{}", lead.as_str().expect("an id"));
        for change in [
            json!({"based_on": "editor"}),
            json!({"based_on": "editor", "description": "x"}),
            json!({"name": "Leader"}),
            json!({"based_on": null}),
        ] {
            rig.ok("PATCH", &path, change).await;
        }
        let log = rig
            .ok("GET", "/activity?collection=roles&sort=id", Value::Null)
            .await;
        let entries = log.as_array().cloned().unwrap_or_default();
        let of_lead: Vec<_> = entries
            .iter()
            .filter(|e| e["item"] == lead)
            .map(|e| {
                (
                    e["action"].as_str().unwrap_or(""),
                    e["before"].clone(),
                    e["after"].clone(),
                )
            })
            .collect();
        let base = |id: &Value| json!({ "based_on": id });
        let expected = [
            ("create", Value::Null, base(&author)),
            ("update", base(&author), base(&editor)),
            // The same base again, and a change that names no base, record none.
            ("update", Value::Null, Value::Null),
            ("update", Value::Null, Value::Null),
            ("update", base(&editor), base(&Value::Null)),
        ];
        assert_eq!(of_lead, expected);
    })
    .await;
}
