//! The ID type of a new collection through the API (issue #286).
//!
//! The closest test is `previews_of_a_collection_and_a_field_write_nothing` in `schema_editor.rs`, which previews and makes
//! collections the same way; that file is at its 300-line limit, so the ID type checks are a file of their own.

mod common;

use common::api::{ok, sql_of};
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The ID type of a new collection (issue #286): previewed as a UUID column, shown by `/collections` and `/model/export`, and
/// refused when it is not a known type.
async fn id_type_is_chosen_and_shown(s: &Services, admin: &str) {
    let body = json!({"collection": "events", "meta": {"id_type": "uuid7"}, "fields": [{"field": "name", "type": "string"}]});
    let sql = sql_of(&ok(s, "POST", "/collections?preview=true", admin, body.clone()).await);
    assert!(sql[0].contains("\"id\" uuid PRIMARY KEY"), "{sql:?}");
    ok(s, "POST", "/collections", admin, body).await;
    let shown = ok(s, "GET", "/collections/events", admin, Value::Null).await;
    assert_eq!(shown["meta"]["id_type"], "uuid7");
    let export = ok(s, "GET", "/model/export", admin, Value::Null).await;
    let events = export["collections"]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["collection"] == "events"));
    assert_eq!(
        events.map(|c| c["meta"]["id_type"].clone()),
        Some(json!("uuid7"))
    );
    let odd = json!({"collection": "odd", "meta": {"id_type": "uuid9"}});
    assert_eq!(
        send(s, "POST", "/collections", Some(admin), odd)
            .await
            .status,
        400
    );
}

/// The version digit of the UUID key of an item (`xxxxxxxx-xxxx-Vxxx-…`); None for a number.
fn version(item: &Value) -> Option<char> {
    item["id"]
        .as_str()
        .filter(|k| k.len() == 36)
        .and_then(|k| k.chars().nth(14))
}

/// A collection made without an ID type gets a random UUID (issue #286 review: the API and the admin have one default), and a
/// collection of the export, posted again under a new name, keeps the ID type the export wrote.
async fn the_default_is_uuid4_and_the_export_round_trips(s: &Services, admin: &str) {
    let plain = json!({"collection": "notes", "fields": [{"field": "name", "type": "string"}]});
    ok(s, "POST", "/collections", admin, plain).await;
    let notes = ok(s, "GET", "/collections/notes", admin, Value::Null).await;
    assert_eq!(notes["meta"]["id_type"], "uuid4");
    let made = ok(s, "POST", "/items/notes", admin, json!({"name": "n"})).await;
    assert_eq!(version(&made), Some('4'), "{made}");

    let export = ok(s, "GET", "/model/export", admin, Value::Null).await;
    let mut events = export["collections"]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["collection"] == "events"))
        .cloned()
        .unwrap_or_default();
    events["collection"] = json!("events_copy");
    let fields: Vec<Value> = events["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["field"] != "id")
        .map(|f| json!({"field": f["field"], "type": f["type"]}))
        .collect();
    events["fields"] = json!(fields);
    ok(s, "POST", "/collections", admin, events).await;
    let copy = ok(s, "GET", "/collections/events_copy", admin, Value::Null).await;
    assert_eq!(copy["meta"]["id_type"], "uuid7");
}

/// `PATCH /collections/:c` switches a UUID collection between random and time-ordered keys for new items; keys that exist stay,
/// and a switch between numbers and UUIDs is refused (issue #286).
async fn a_uuid_collection_switches_for_new_items_only(s: &Services, admin: &str) {
    let old = ok(s, "POST", "/items/notes", admin, json!({"name": "before"})).await;
    let switch = json!({"meta": {"id_type": "uuid7"}});
    ok(s, "PATCH", "/collections/notes", admin, switch).await;
    let notes = ok(s, "GET", "/collections/notes", admin, Value::Null).await;
    assert_eq!(notes["meta"]["id_type"], "uuid7");
    let new = ok(s, "POST", "/items/notes", admin, json!({"name": "after"})).await;
    assert_eq!((version(&old), version(&new)), (Some('4'), Some('7')));
    let kept = format!("/items/notes/{}", old["id"].as_str().unwrap_or_default());
    assert_eq!(
        ok(s, "GET", &kept, admin, Value::Null).await["name"],
        "before"
    );
    for refused in ["number", "uuid9"] {
        let body = json!({"meta": {"id_type": refused}});
        let answer = send(s, "PATCH", "/collections/notes", Some(admin), body).await;
        assert_eq!(answer.status, 400, "{refused}: {:?}", answer.body);
    }
    let articles = json!({"meta": {"id_type": "uuid4"}});
    let answer = send(s, "PATCH", "/collections/articles", Some(admin), articles).await;
    assert_eq!(answer.status, 400, "a number collection stays numbers");
}

/// A `text` collection (issue #509): previewed as a text key, a new item needs its key (400 without, or with a badly written one), the
/// item is read at its key, and the collection can't switch to another ID type.
async fn a_text_collection_takes_the_key_it_is_given(s: &Services, admin: &str) {
    let body = json!({"collection": "codes", "meta": {"id_type": "text"}, "fields": [{"field": "name", "type": "string"}]});
    let sql = sql_of(&ok(s, "POST", "/collections?preview=true", admin, body.clone()).await);
    assert!(sql[0].contains("\"id\" text PRIMARY KEY"), "{sql:?}");
    ok(s, "POST", "/collections", admin, body).await;
    for bad in [
        json!({"name": "none"}),
        json!({"id": "a b", "name": "space"}),
    ] {
        let refused = send(s, "POST", "/items/codes", Some(admin), bad).await;
        assert_eq!(refused.status, 400, "{:?}", refused.body);
    }
    let made = ok(
        s,
        "POST",
        "/items/codes",
        admin,
        json!({"id": "SKU-1", "name": "one"}),
    )
    .await;
    assert_eq!(made["id"], "SKU-1");
    assert_eq!(
        ok(s, "GET", "/items/codes/SKU-1", admin, Value::Null).await["name"],
        "one"
    );
    let switch = json!({"meta": {"id_type": "uuid4"}});
    let answer = send(s, "PATCH", "/collections/codes", Some(admin), switch).await;
    assert_eq!(answer.status, 400, "a text collection keeps its text keys");
}

/// A collection of a single item never has a key a person types (issue #1015): a 400 at `is_single` when it is made, previewed or
/// changed, and nothing is made; with a generated key its item saves.
async fn a_single_item_has_a_generated_key(s: &Services, admin: &str) {
    let body = |id_type: &str| json!({"collection": "home", "meta": {"is_single": true, "id_type": id_type}, "fields": [{"field": "name", "type": "string"}]});
    let single = json!({"meta": {"is_single": true}});
    let export = json!({"collections": [
        {"collection": "fine", "meta": {"id_type": "uuid4"}},
        {"collection": "home", "meta": {"is_single": true, "id_type": "text"}},
    ]});
    for (method, path, sent) in [
        ("POST", "/collections", body("text")),
        ("POST", "/collections?preview=true", body("text")),
        ("PATCH", "/collections/codes", single),
        ("POST", "/model/import", export),
    ] {
        let refused = send(s, method, path, Some(admin), sent).await;
        assert_eq!(refused.status, 400, "{path}: {:?}", refused.body);
        assert_eq!(refused.body["errors"][0]["field"], "is_single", "{path}");
    }
    let none = send(s, "GET", "/collections/home", Some(admin), Value::Null).await;
    assert_eq!(none.status, 403, "nothing is made");
    let codes = ok(s, "GET", "/collections/codes", admin, Value::Null).await;
    assert_eq!(codes["meta"]["is_single"], false);

    ok(s, "POST", "/collections", admin, body("uuid7")).await;
    let saved = ok(s, "PATCH", "/items/home", admin, json!({"name": "one"})).await;
    assert_eq!(
        (version(&saved), &saved["name"]),
        (Some('7'), &json!("one"))
    );
    let typed = json!({"meta": {"id_type": "text"}});
    let refused = send(s, "PATCH", "/collections/home", Some(admin), typed).await;
    assert_eq!(refused.status, 400, "{:?}", refused.body);
    assert_eq!(refused.body["errors"][0]["field"], "is_single");
}

#[tokio::test]
async fn a_new_collection_takes_its_id_type_and_the_api_shows_it() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        id_type_is_chosen_and_shown(&s, &admin).await;
        the_default_is_uuid4_and_the_export_round_trips(&s, &admin).await;
        a_uuid_collection_switches_for_new_items_only(&s, &admin).await;
        a_text_collection_takes_the_key_it_is_given(&s, &admin).await;
        a_single_item_has_a_generated_key(&s, &admin).await;
    })
    .await;
}
