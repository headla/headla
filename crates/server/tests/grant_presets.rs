//! Presets of grants through the routes: a request with several items is filled in item by item (issue #1172), and a grant is saved and
//! shown with its presets, or refused (issue #1310).
//!
//! The closest tests are those of `presets.rs` in `headla-services`, which write one item at a time; the list is read by the handler.
//! What makes a preset wrong is tested in `crates/access/src/rules/presets_tests.rs`; `grant_columns.rs` holds the answers of the API to
//! the column list of a grant and is near 300 lines.

use headla_testkit::{with_env, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

mod common;
use common::api::{as_admin, as_admin_and_author, ok};
use common::{access_token, code, send, Services};

/// The allow grant of the demo author for `privilege` on the articles; `more` is added to the body.
fn grant(privilege: &str, more: Value) -> Value {
    let mut body = json!({"role": "author", "collection": "articles", "privilege": privilege, "effect": "allow"});
    for (k, v) in more.as_object().cloned().unwrap_or_default() {
        body[k.as_str()] = v;
    }
    body
}

/// The author's grant to add articles, as the list shows it to `token`.
async fn listed(s: &Services, token: &str) -> Value {
    let all = ok(s, "GET", "/permissions?role=author", token, Value::Null).await;
    let grants = all.as_array().cloned().unwrap_or_default();
    let mine = |g: &Value| g["collection"] == "articles" && g["privilege"] == "insert";
    grants.into_iter().find(mine).unwrap_or_default()
}

#[tokio::test]
async fn a_batch_create_fills_each_item() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        sqlx::query("UPDATE headla_grants SET presets = '{\"status\": \"archived\"}' WHERE collection = 'articles'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        s.ctx.written().await;
        let body = json!([{"title": "One"}, {"title": "Two", "status": "draft"}, {"title": "Three"}]);
        let made = send(&s, "POST", "/items/articles", Some(&editor), body).await;
        assert_eq!(made.status, 200, "{}", made.body);
        let items = made.body["data"].as_array().cloned().unwrap_or_default();
        let status: Vec<&Value> = items.iter().map(|i| &i["status"]).collect();
        assert_eq!(status, ["archived", "draft", "archived"]);
    })
    .await;
}

#[tokio::test]
async fn presets_are_saved_and_shown() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let save = |more: Value| ok(&s, "POST", "/permissions", &admin, grant("insert", more));
        let presets = json!({"status": "draft", "published_on": {"_fn": "now"}});
        let saved = save(json!({ "presets": presets })).await;
        assert_eq!(saved["presets"], presets, "{saved}");
        assert_eq!(listed(&s, &admin).await, saved);
        // A change that does not mention them keeps them.
        let limited = save(json!({"columns": ["title"]})).await;
        assert_eq!(
            (&limited["columns"], &limited["presets"]),
            (&json!(["title"]), &presets)
        );
        // A refused change leaves the grant as it was.
        for wrong in [
            json!({"gone": 1}),
            json!({"views": "many"}),
            json!([]),
            json!("draft"),
        ] {
            let body = grant("insert", json!({ "presets": wrong }));
            let r = send(&s, "POST", "/permissions", Some(&admin), body).await;
            assert_eq!(
                (r.status, code(&r)),
                (400, json!("INVALID_BODY")),
                "{wrong}: {}",
                r.body
            );
        }
        assert_eq!(listed(&s, &admin).await, limited);
        // Null and an empty object take them away, and a deny drops them; a grant without presets does not name them.
        for none in [
            json!({"presets": null}),
            json!({"presets": {}}),
            json!({"effect": "deny"}),
        ] {
            save(json!({ "presets": presets })).await;
            let saved = save(none.clone()).await;
            assert_eq!(saved.get("presets"), None, "{none}");
            assert_eq!(listed(&s, &admin).await, saved);
        }
    })
    .await;
}

// Closest test: `presets_are_saved_and_shown` above, which asks as an administrator, who sees every grant whole.
#[tokio::test]
async fn a_holder_of_the_grant_sees_only_the_presets_of_fields_they_may_read() {
    with_env(true, |env| async move {
        let (s, admin, author) = as_admin_and_author(&env).await;
        let presets = json!({"status": "draft", "author": 1});
        let save = |body: Value| ok(&s, "POST", "/permissions", &admin, body);
        save(grant("insert", json!({ "presets": presets }))).await;
        assert_eq!(listed(&s, &author).await["presets"], presets);
        let read = |columns: Value| async move {
            // Everyone holds the read grants of the public role too.
            for role in ["author", "anon"] {
                save(grant("select", json!({"role": role, "columns": columns}))).await;
            }
        };
        read(json!(["title", "status"])).await;
        assert_eq!(
            listed(&s, &author).await["presets"],
            json!({"status": "draft"})
        );
        read(json!(["title"])).await;
        let seen = listed(&s, &author).await;
        assert_eq!(
            (&seen["effect"], seen.get("presets")),
            (&json!("allow"), None)
        );
        read(Value::Null).await;
        save(grant("select", json!({"effect": "deny"}))).await;
        assert_eq!(
            listed(&s, &author).await.get("presets"),
            None,
            "may read nothing"
        );
        assert_eq!(listed(&s, &admin).await["presets"], presets);
    })
    .await;
}

#[tokio::test]
async fn an_author_creates_an_article_and_it_is_a_draft() {
    with_env(true, |env| async move {
        let (s, admin, author) = as_admin_and_author(&env).await;
        // Without the preset a new article is archived, so a draft comes from the preset.
        let default = json!({"schema": {"default_value": "archived"}});
        ok(&s, "PATCH", "/fields/articles/status", &admin, default).await;
        let limited = json!({"columns": ["title", "author"]});
        ok(&s, "POST", "/permissions", &admin, grant("insert", limited)).await;
        let status = |title: &'static str| {
            let body = json!({"title": title, "author": 1});
            let made = ok(&s, "POST", "/items/articles", &author, body);
            async { made.await["status"].clone() }
        };
        assert_eq!(status("One").await, "archived");
        let presets = json!({"columns": ["title", "author"], "presets": {"status": "draft"}});
        ok(&s, "POST", "/permissions", &admin, grant("insert", presets)).await;
        assert_eq!(status("Two").await, "draft");
        // The author still may not write the field.
        let sent = json!({"title": "Three", "author": 1, "status": "published"});
        let refused = send(&s, "POST", "/items/articles", Some(&author), sent).await;
        assert_eq!(
            (refused.status, code(&refused)),
            (403, json!("PERMISSION_DENIED"))
        );
    })
    .await;
}

/// The presets before and after of the last change of a grant, as the log shows them to `admin`.
async fn logged(s: &Services, admin: &str) -> [Value; 2] {
    let uri = "/activity?collection=grants&sort=-id&limit=1";
    let entry = ok(s, "GET", uri, admin, Value::Null).await[0].clone();
    ["before", "after"].map(|side| entry[side].clone())
}

#[tokio::test]
async fn the_change_is_in_the_activity_log() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let save = |more: Value| ok(&s, "POST", "/permissions", &admin, grant("insert", more));
        let of = |presets: Value| json!({ "presets": presets });
        let (first, second) = (json!({"status": "draft"}), json!({"status": "archived"}));
        save(json!({})).await;
        assert_eq!(logged(&s, &admin).await, [Value::Null, Value::Null]);
        save(of(first.clone())).await;
        assert_eq!(
            logged(&s, &admin).await,
            [of(Value::Null), of(first.clone())]
        );
        let id = save(of(second.clone())).await["id"].clone();
        assert_eq!(logged(&s, &admin).await, [of(first), of(second.clone())]);
        // Removing the grant removes its presets.
        let removed = send(
            &s,
            "DELETE",
            &format!("/permissions/{id}"),
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(removed.status, 204);
        assert_eq!(logged(&s, &admin).await, [of(second), of(Value::Null)]);
    })
    .await;
}
