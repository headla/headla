//! The model part of an export and an empty project, shared by the model import tests (`model_import.rs`), the SQL types of the
//! key and link columns of the text collection of those tests, and one linked item of each ID type (issue #509).

use super::api::ok;
use super::{send, Services};
use headla_core::{files::COLLECTION, Audit, Caller};
use headla_testkit::Env;
use serde_json::{json, Value};

/// The model part of `GET /model/export`: its collections, fields and indexes (roles, access policies and grants are not imported).
pub async fn model(s: &Services, admin: &str) -> Value {
    let e = ok(s, "GET", "/model/export", admin, Value::Null).await;
    json!({"collections": e["collections"], "fields": e["fields"], "indexes": e["indexes"]})
}

/// Delete every collection, so the project is empty. The API refuses to delete `files` (issue #1447), so that one goes through the
/// repository, first: the requests after it clear the cache.
pub async fn empty(env: &Env, s: &Services, admin: &str) {
    let all = ok(s, "GET", "/collections", admin, Value::Null).await;
    let audit = Audit::new(&Caller::system(None), "delete", "collections", COLLECTION);
    let files = env.repos.schema.delete_collection(COLLECTION, audit).await;
    assert!(files.is_ok(), "{files:?}");
    for c in all.as_array().into_iter().flatten() {
        let name = c["collection"].as_str().unwrap_or_default();
        if name == COLLECTION {
            continue;
        }
        let gone = send(
            s,
            "DELETE",
            &format!("/collections/{name}"),
            Some(admin),
            Value::Null,
        )
        .await;
        assert!(
            gone.status < 300 || gone.status == 403,
            "{name}: {:?}",
            gone.body
        );
    }
    let left = ok(s, "GET", "/collections", admin, Value::Null).await;
    assert_eq!(left, json!([]), "the project is empty");
}

/// The SQL types of the key of `rooms` and of the link `events.room` to it, as `table.column`, sorted.
pub async fn column_types(pool: &sqlx::PgPool) -> Vec<(String, String)> {
    let mut out = vec![];
    for (name, table, column) in [
        ("events.room", "events", "room"),
        ("rooms.id", "rooms", "id"),
    ] {
        let ty: Option<String> = sqlx::query_scalar(
            "SELECT data_type FROM information_schema.columns WHERE table_name = $1 AND column_name = $2",
        )
        .bind(table)
        .bind(column)
        .fetch_optional(pool)
        .await
        .unwrap_or_default();
        out.push((name.to_string(), ty.unwrap_or_default()));
    }
    out
}

/// One item of each ID type, all linked from one event: a venue (a number key), a room (the text key `hall-a`) and a guest (a
/// random UUID); the event's own key is a time-ordered UUID, and the guest links back to it. Answers them as [`items_seen`] reads them.
pub async fn linked_items(s: &Services, admin: &str) -> Value {
    let venue = ok(s, "POST", "/items/venues", admin, json!({"city": "Oslo"})).await;
    let room = json!({"id": "hall-a", "seats": 40});
    ok(s, "POST", "/items/rooms", admin, room).await;
    let guest = json!({"name": "Ann", "email": "a@example.com"});
    let guest = ok(s, "POST", "/items/people", admin, guest).await;
    let event =
        json!({"title": "Launch", "venue": venue["id"], "room": "hall-a", "guests": [guest["id"]]});
    let event = ok(s, "POST", "/items/events", admin, event).await;
    let first = json!({"first_event": event["id"]});
    let person = format!("/items/people/{}", guest["id"].as_str().unwrap_or_default());
    ok(s, "PATCH", &person, admin, first).await;
    items_seen(s, admin).await
}

/// Every item of the four collections with its key, and the event and the person with their links read through to their targets.
pub async fn items_seen(s: &Services, admin: &str) -> Value {
    let mut all = serde_json::Map::new();
    for (c, fields) in [
        ("people", "id,name,email,first_event.id,first_event.title"),
        ("venues", "*"),
        ("rooms", "*"),
    ] {
        let items = ok(
            s,
            "GET",
            &format!("/items/{c}?fields={fields}"),
            admin,
            Value::Null,
        )
        .await;
        all.insert(c.to_string(), items);
    }
    let events = "/items/events?fields=id,title,guests,venue.id,venue.city,room.id,room.seats";
    let events = ok(s, "GET", events, admin, Value::Null).await;
    all.insert("events".to_string(), events);
    Value::Object(all)
}

/// The items made before the export, one of each ID type, keep their keys and links when the export is imported back into the
/// project that holds them (issue #509): the import finds nothing to make and every link still reads through to its target.
pub async fn keys_and_links_survive_the_import(
    s: &Services,
    admin: &str,
    export: &Value,
    items: &Value,
) {
    let event = &items["events"][0];
    let guest = &items["people"][0]["id"];
    assert_eq!(
        event["room"],
        json!({"id": "hall-a", "seats": 40}),
        "{items}"
    );
    assert_eq!(event["venue"]["city"], "Oslo", "{items}");
    assert!(event["venue"]["id"].is_i64(), "{items}");
    assert_eq!(event["guests"], json!([guest]), "{items}");
    // The link from a person to the time-ordered event reads through to it.
    let first = json!({"id": event["id"], "title": "Launch"});
    assert_eq!(items["people"][0]["first_event"], first, "{items}");
    assert_eq!(
        event["id"].as_str().map(|k| k.chars().nth(14)),
        Some(Some('7'))
    );
    let done = ok(s, "POST", "/model/import", admin, export.clone()).await;
    assert_eq!(done["collections"], json!([]), "{done}");
    assert_eq!(
        &items_seen(s, admin).await,
        items,
        "the same keys and links"
    );
}
