//! `/fields` through the API router of this crate (issue #577): the exact answer of one field, of every field of a collection,
//! of every field the caller sees, and of `?preview=true`.
//!
//! The closest test is `each_demo_role_reads_what_it_may_do` in `abilities.rs`, which builds the same router; it cannot be
//! extended, because it asks another route (`/users/me/abilities`). `field_dto.rs` reads the field DTOs without the router, so it
//! cannot reach the handlers of `/fields`. The merge gate's mutation run (#521) runs only the tests of the crate it changes, so
//! the handlers of `headla-api` need a test in `headla-api` that reaches them.

mod common;

use common::send as call;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};

/// The access token of the demo administrator.
async fn admin(app: &axum::Router) -> String {
    common::sign_in(app, "admin@example.com", ADMIN_PW).await
}

/// `PATCH /fields/articles/status` with `body`.
async fn patch_status(app: &axum::Router, token: Option<&str>, body: Value) -> (u16, Value) {
    call(
        app,
        "PATCH",
        "/fields/articles/status",
        token,
        &body.to_string(),
    )
    .await
}

/// The place of a field in the item form (issue #495): its control gives one, a field may name its own, null goes back.
async fn place_of_a_field(app: &axum::Router, t: Option<&str>) {
    let place = |v: &Value| v["data"]["meta"]["place"].clone();
    let (_, status) = call(app, "GET", "/fields/articles/status", t, "").await;
    assert_eq!(place(&status), "details", "a dropdown is a detail");
    let (st, made) = patch_status(app, t, json!({"meta": {"place": "main"}})).await;
    assert_eq!((st, place(&made)), (200, json!("main")), "{made}");
    let (_, kept) = call(app, "GET", "/fields/articles/status", t, "").await;
    assert_eq!(place(&kept), "main", "stored");
    let (st, _) = patch_status(app, t, json!({"meta": {"place": "side"}})).await;
    assert_eq!(st, 400, "not a place");
    let (st, back) = patch_status(app, t, json!({"meta": {"place": null}})).await;
    assert_eq!((st, place(&back)), (200, json!("details")), "{back}");
}

/// The layout of a field (issue #284): none until chosen; a width, a heading and the fold are stored, checked and sent back; null clears.
/// The closest test is `place_of_a_field` above; it cannot be extended, because the place has a default from the control and these have none.
async fn layout_of_a_field(app: &axum::Router, t: Option<&str>) {
    let meta = |v: &Value| v["data"]["meta"].clone();
    let body = json!({"meta": {"width": "half", "section": "Contact", "collapsible": true}});
    let (st, made) = patch_status(app, t, body).await;
    assert_eq!(st, 200, "{made}");
    let (width, section, fold) = (
        meta(&made)["width"].clone(),
        meta(&made)["section"].clone(),
        meta(&made)["collapsible"].clone(),
    );
    assert_eq!(
        (width, section, fold),
        (json!("half"), json!("Contact"), json!(true))
    );
    let (_, kept) = call(app, "GET", "/fields/articles/status", t, "").await;
    assert_eq!(meta(&kept)["section"], "Contact", "stored");
    for bad in [
        json!({"width": "third"}),
        json!({"section": "x".repeat(81)}),
        json!({"width": 3}),
    ] {
        let (st, _) = patch_status(app, t, json!({"meta": bad.clone()})).await;
        assert_eq!(st, 400, "{bad}");
    }
    let (st, back) = patch_status(app, t, json!({"meta": {"width": null, "section": null}})).await;
    let cleared = (
        meta(&back)["width"].clone(),
        meta(&back)["section"].clone(),
        meta(&back)["collapsible"].clone(),
    );
    assert_eq!(
        (st, cleared),
        (200, (json!(null), json!(null), json!(false))),
        "{back}"
    );
    let (st, _) = patch_status(app, t, json!({"meta": {"collapsible": true}})).await;
    assert_eq!(st, 400, "a fold needs a heading");
    // A new field may be made with a layout.
    let new = json!({"field": "phone", "type": "string", "meta": {"width": "full", "section": "Contact", "collapsible": true}}).to_string();
    let (st, made) = call(app, "POST", "/fields/articles", t, &new).await;
    assert_eq!(st, 200, "{made}");
    let (_, got) = call(app, "GET", "/fields/articles/phone", t, "").await;
    let layout = ["width", "section", "collapsible"].map(|k| meta(&got)[k].clone());
    assert_eq!(layout, [json!("full"), json!("Contact"), json!(true)]);
}

#[tokio::test]
async fn the_fields_routes_answer_the_fields_the_caller_sees() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let t = admin(&app).await;
        let t = Some(t.as_str());

        // One field: its whole body, pinned.
        let (st, one) = call(&app, "GET", "/fields/articles/title", t, "").await;
        assert_eq!(st, 200, "{one}");
        let title = json!({
            "collection": "articles", "field": "title", "type": "string",
            "meta": {
                "required": true, "readonly": false, "hidden": false, "searchable": true, "full_text": false,
                "help_text": "", "label": null, "place": "main", "width": null, "section": null, "collapsible": false, "kind": null, "options": null,
                "control": "text", "control_options": {"placeholder": "Article title", "max_length": null},
                "format": "plain", "format_options": {"max_length": null}
            },
            "schema": {
                "name": "title", "is_primary_key": false, "has_auto_increment": false, "is_nullable": false,
                "is_unique": false, "is_indexed": false, "default_value": null, "foreign_key_table": null,
                "foreign_key_column": null, "on_delete": null, "related_field": null, "junction_collection": null,
                "junction_field": null
            },
            "can_read": true, "can_create": true, "can_update": true
        });
        assert_eq!(one["data"], title, "one field");

        // Every field of the collection: the names in order, and each the same body as when it is asked alone.
        let (st, all) = call(&app, "GET", "/fields/articles", t, "").await;
        assert_eq!(st, 200, "{all}");
        let list = all["data"].as_array().cloned().unwrap_or_default();
        let names: Vec<&str> = list.iter().filter_map(|f| f["field"].as_str()).collect();
        let demo = [
            "id", "title", "slug", "status", "author", "body", "views", "featured", "published_on", "tags", "date_created",
            "date_updated", "cover",
        ];
        assert_eq!(names, demo, "the fields of articles");
        assert_eq!(list.iter().find(|f| f["field"] == "title"), Some(&one["data"]));

        // Every field the caller sees: the articles' fields among them, the same bodies.
        let (st, every) = call(&app, "GET", "/fields", t, "").await;
        assert_eq!(st, 200, "{every}");
        let of_articles: Vec<Value> = every["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|f| f["collection"] == "articles")
            .cloned()
            .collect();
        assert_eq!(of_articles, list);

        place_of_a_field(&app, t).await;
        layout_of_a_field(&app, t).await;

        // A field that does not exist answers 403, as one the caller may not see.
        let (st, _) = call(&app, "GET", "/fields/articles/no_such_field", t, "").await;
        assert_eq!(st, 403);

        // `?preview=true` answers the SQL and makes nothing.
        let body = json!({"field": "subtitle", "type": "string"}).to_string();
        let (st, sql) = call(&app, "POST", "/fields/articles?preview=true", t, &body).await;
        assert_eq!(st, 200, "{sql}");
        let alter = r#"ALTER TABLE "articles" ADD COLUMN "subtitle" text"#;
        assert_eq!(sql, json!({"data": {"sql": [alter]}}), "the preview");
        let (st, _) = call(&app, "GET", "/fields/articles/subtitle", t, "").await;
        assert_eq!(st, 403, "a preview makes no field");
    })
    .await;
}
