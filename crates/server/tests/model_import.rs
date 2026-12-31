//! The model import through the API (issues #459, #509): items of each ID type keep their keys and links through an export and an
//! import, an export read back into an empty project gives the same export, an import that
//! fails half way changes nothing, a collection of another ID type is reported and left, a collection with no ID type is a number
//! collection, a preview writes nothing, and only a caller who may make collections imports.
//!
//! The closest test is `the_default_is_uuid4_and_the_export_round_trips` in `collection_id_types.rs`: it posts one collection of an
//! export to `POST /collections` by hand. The import needs a whole project emptied and read back, so these cases have a file of their
//! own (that file is near its 300-line limit too).

mod common;

use common::api::ok;
use common::model_export::{
    column_types, empty, keys_and_links_survive_the_import, linked_items, model,
};
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// A `uuid4`, a `uuid7`, a `number` and a `text` collection (issue #509, linked from the events; each person links to the `uuid7`
/// events), a many-to-many between two of them (its junction has a unique index on its
/// two links), a link with a label, a unique field and an index on two fields.
async fn the_model_of_the_issue(s: &Services, admin: &str) {
    let made = [
        json!({"collection": "people", "meta": {"id_type": "uuid4", "icon": "user", "singular": "Person"},
            "fields": [{"field": "name", "type": "string"}, {"field": "email", "type": "string", "schema": {"is_unique": true}}]}),
        json!({"collection": "events", "meta": {"id_type": "uuid7", "color": "#0E9F8E"},
            "fields": [{"field": "title", "type": "string"}, {"field": "rank", "type": "integer"}]}),
        json!({"collection": "venues", "meta": {"id_type": "number", "description": "Where it happens"},
            "fields": [{"field": "city", "type": "string", "meta": {"label": "Town"}}]}),
        json!({"collection": "rooms", "meta": {"id_type": "text"}, "fields": [{"field": "seats", "type": "integer"}]}),
    ];
    for body in made {
        ok(s, "POST", "/collections", admin, body).await;
    }
    let m2m =
        json!({"kind": "m2m", "collection": "events", "related": "people", "alias": "guests"});
    ok(s, "POST", "/relations", admin, m2m).await;
    let link = json!({"field": "venue", "type": "m2o", "meta": {"label": "Venue", "kind": ["m2o"]}, "schema": {"foreign_key_table": "venues"}});
    ok(s, "POST", "/fields/events", admin, link).await;
    let room = json!({"field": "room", "type": "m2o", "meta": {"kind": ["m2o"]}, "schema": {"foreign_key_table": "rooms"}});
    ok(s, "POST", "/fields/events", admin, room).await;
    let first = json!({"field": "first_event", "type": "m2o", "meta": {"kind": ["m2o"]}, "schema": {"foreign_key_table": "events"}});
    ok(s, "POST", "/fields/people", admin, first).await;
    ok(
        s,
        "POST",
        "/indexes/events",
        admin,
        json!({"fields": ["rank", "title"]}),
    )
    .await;
}

/// A preview of the import into the empty project names the SQL it would run and writes nothing.
async fn a_preview_writes_nothing(s: &Services, admin: &str, export: &Value) {
    let preview = ok(
        s,
        "POST",
        "/model/import?preview=true",
        admin,
        export.clone(),
    )
    .await;
    assert!(
        preview["sql"]
            .to_string()
            .contains("CREATE TABLE \\\"events\\\""),
        "{preview}"
    );
    // The diff of the import names the text collection as new, with a text key column (issue #509).
    let sql = preview["sql"].to_string();
    let table = sql.find("CREATE TABLE \\\"rooms\\\"").map(|at| &sql[at..]);
    let key = table.and_then(|t| t.split(',').next()).unwrap_or_default();
    assert!(key.contains("\\\"id\\\" text"), "{sql}");
    let rooms = preview["changes"].as_array().into_iter().flatten();
    let rooms: Vec<&Value> = rooms.filter(|c| c["collection"] == "rooms").collect();
    assert_eq!(
        rooms.first().map(|c| &c["made"]),
        Some(&json!(true)),
        "{preview}"
    );
    assert_eq!(
        ok(s, "GET", "/collections", admin, Value::Null).await,
        json!([]),
        "a preview writes nothing"
    );
}

/// The keys of each imported collection are of its ID type, the many-to-many links them, and the link to a text collection holds its
/// text key.
async fn the_keys_keep_their_id_types(s: &Services, admin: &str) {
    let person = json!({"name": "Ann", "email": "a@example.com"});
    let guest = ok(s, "POST", "/items/people", admin, person).await;
    let room = ok(
        s,
        "POST",
        "/items/rooms",
        admin,
        json!({"id": "hall-a", "seats": 40}),
    )
    .await;
    assert_eq!(room["id"], "hall-a", "{room}");
    let event = json!({"title": "Launch", "guests": [guest["id"]], "room": "hall-a"});
    let made = ok(s, "POST", "/items/events", admin, event).await;
    assert_eq!(
        made["id"].as_str().map(|k| k.chars().nth(14)),
        Some(Some('7')),
        "{made}"
    );
    assert_eq!(made["room"], "hall-a", "{made}");
}

#[tokio::test]
async fn an_export_imported_into_an_empty_project_gives_the_same_export() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        the_model_of_the_issue(&s, &admin).await;
        let items = linked_items(&s, &admin).await;
        let before = model(&s, &admin).await;
        let export = ok(&s, "GET", "/model/export", &admin, Value::Null).await;
        keys_and_links_survive_the_import(&s, &admin, &export, &items).await;
        // The export keeps the text ID type and the link to it; its key and link columns are text (issue #509).
        let rooms = export["collections"].as_array().into_iter().flatten();
        let rooms: Vec<&Value> = rooms.filter(|c| c["collection"] == "rooms").collect();
        assert_eq!(
            rooms.first().map(|c| &c["meta"]["id_type"]),
            Some(&json!("text"))
        );
        let columns = column_types(&env.db.pool).await;
        let text = |c: &str| (c.to_string(), "text".to_string());
        assert_eq!(columns, [text("events.room"), text("rooms.id")]);
        empty(&env, &s, &admin).await;
        a_preview_writes_nothing(&s, &admin, &export).await;
        let done = ok(&s, "POST", "/model/import", &admin, export.clone()).await;
        assert!(
            done["collections"].as_array().is_some_and(|c| c.len() >= 4),
            "{done}"
        );
        assert_eq!(done["kept"], json!([]));
        let after = model(&s, &admin).await;
        assert_eq!(after, before, "the import gives the same export");
        assert_eq!(
            column_types(&env.db.pool).await,
            columns,
            "the columns come back as text"
        );
        the_keys_keep_their_id_types(&s, &admin).await;
        let again = ok(&s, "POST", "/model/import", &admin, export).await;
        assert_eq!(
            again["collections"],
            json!([]),
            "a second import finds nothing to make"
        );
    })
    .await;
}

#[tokio::test]
async fn an_import_that_fails_half_way_changes_nothing() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let before = model(&s, &admin).await;
        // The database refuses the second table (a table of that name is there, though no collection is), after the first was made.
        sqlx::query("CREATE TABLE stray (x integer)")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let body = json!({"collections": [
            {"collection": "first_one", "meta": {"id_type": "uuid7"}},
            {"collection": "stray", "meta": {"id_type": "number"}},
        ], "fields": [{"collection": "first_one", "field": "name", "type": "string"}]});
        let failed = send(&s, "POST", "/model/import", Some(&admin), body).await;
        assert!(failed.status >= 400, "{:?}", failed.body);
        assert_eq!(
            model(&s, &admin).await,
            before,
            "nothing of the import is there"
        );
        let made: Option<String> = sqlx::query_scalar("SELECT to_regclass('first_one')::text")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(made, None, "the first table was rolled back");
        // A wrong part at the end is refused before anything runs.
        let late =
            json!({"collections": [{"collection": "second_one"}, {"collection": "Bad Name"}]});
        assert_eq!(
            send(&s, "POST", "/model/import", Some(&admin), late)
                .await
                .status,
            400
        );
        // The options of a collection are checked as `POST /collections` checks them.
        for meta in [
            json!({"label": "x".repeat(101)}),
            json!({"title_field": "nothing"}),
            json!({"sort": 10_001}),
        ] {
            let odd = json!({"collections": [{"collection": "third_one", "meta": meta}]});
            let refused = send(&s, "POST", "/model/import", Some(&admin), odd).await;
            assert_eq!(refused.status, 400, "{meta}: {:?}", refused.body);
        }
        assert_eq!(model(&s, &admin).await, before);
    })
    .await;
}

#[tokio::test]
async fn a_collection_of_another_id_type_is_reported_and_one_without_is_a_number() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let notes = json!({"collection": "notes", "meta": {"id_type": "uuid4"}});
        ok(&s, "POST", "/collections", &admin, notes).await;
        // The export puts `old_ones` at the place `notes` has in this project: it goes after the others instead.
        let taken =
            ok(&s, "GET", "/collections/notes", &admin, Value::Null).await["meta"]["sort"].clone();
        assert!(taken.as_i64().is_some_and(|n| n > 0), "{taken}");
        let body = json!({"collections": [
            {"collection": "notes", "meta": {"id_type": "uuid7"}},
            {"collection": "old_ones", "meta": {"sort": taken}},
        ], "fields": [
            {"collection": "notes", "field": "extra", "type": "string"},
            {"collection": "old_ones", "field": "title", "type": "string"},
            // Exported before issue #1008: a long text that is not searched, with its words switch on.
            {"collection": "old_ones", "field": "body", "type": "text", "meta": {"full_text": true, "searchable": false}},
        ]});
        ok(&s, "POST", "/model/import?preview=true", &admin, body.clone()).await;
        let done = ok(&s, "POST", "/model/import", &admin, body).await;
        assert_eq!(done["collections"], json!(["old_ones"]));
        assert_eq!(done["kept"][0]["collection"], "notes");
        assert!(
            done["kept"][0]["reason"]
                .as_str()
                .is_some_and(|r| r.contains("uuid4")),
            "{done}"
        );
        let kept = ok(&s, "GET", "/collections/notes", &admin, Value::Null).await;
        assert_eq!(kept["meta"]["id_type"], "uuid4");
        let fields = ok(&s, "GET", "/fields/notes", &admin, Value::Null).await;
        assert!(
            !fields.to_string().contains("extra"),
            "a reported collection is not changed"
        );
        let text = ok(&s, "GET", "/fields/old_ones/body", &admin, Value::Null).await;
        assert_eq!(text["meta"]["full_text"], false, "{text}");
        let old = ok(&s, "GET", "/collections/old_ones", &admin, Value::Null).await;
        assert_eq!(old["meta"]["id_type"], "number");
        assert!(
            old["meta"]["sort"].as_i64() > taken.as_i64(),
            "two collections never share a place: {} and {taken}",
            old["meta"]["sort"]
        );
        assert_eq!(
            old["meta"]["icon"], "folder",
            "an empty icon is the default icon, as POST /collections makes it"
        );
    })
    .await;
}

#[tokio::test]
async fn only_a_caller_who_may_make_collections_imports() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let editor = access_token(&s, "editor@example.com", EDITOR_PW).await;
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let before = model(&s, &admin).await;
        let body = json!({"collections": [{"collection": "sneaky", "meta": {"id_type": "uuid4"}}]});
        // The right is checked before the body is read: a caller with no right learns nothing of what is wrong with a body.
        let not_an_export = json!({"version": 1});
        for (token, uri, body) in [
            (Some(editor.as_str()), "/model/import", &body),
            (Some(editor.as_str()), "/model/import?preview=true", &body),
            (None, "/model/import", &body),
            (Some(editor.as_str()), "/model/import", &not_an_export),
            (None, "/model/import?preview=true", &not_an_export),
        ] {
            let refused = send(&s, "POST", uri, token, body.clone()).await;
            assert!(
                [401, 403].contains(&refused.status),
                "{uri}: {} {:?}",
                refused.status,
                refused.body
            );
        }
        assert_eq!(model(&s, &admin).await, before);
        let refused = send(&s, "POST", "/model/import", Some(&admin), not_an_export).await;
        assert_eq!(refused.status, 400, "{:?}", refused.body);
    })
    .await;
}
