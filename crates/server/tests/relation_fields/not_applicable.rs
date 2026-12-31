//! Relation-only properties on a field that is not a relation (issue #519), for `relation_fields.rs`: refused with a 422 that
//! names the property, on a new field and on a change, and nothing is made or changed.

use super::common::{send, Services};
use super::ok;
use serde_json::{json, Value};

/// A field that is not a relation takes no relation-only property (issue #519): one on it is refused with a 422 that names the
/// property, and nothing is made or changed, instead of the value being dropped without a word. A collection it names is refused
/// with a 400 by `no_other_field_points_anywhere` (issue #516). The users link
/// (a uuid with `foreign_key_table: "users"`, made by `points_at_users`) is the one exception, and it takes no other such property.
pub async fn relation_properties_on_a_plain_field_are_refused(s: &Services, admin: &str) {
    let users = |extra: (&str, &str)| {
        let mut schema = json!({"foreign_key_table": "users"});
        schema[extra.0] = json!(extra.1);
        json!({"field": "writer", "type": "uuid", "schema": schema})
    };
    let made = [
        (
            json!({"field": "writer", "type": "string", "schema": {"on_delete": "CASCADE"}}),
            "on_delete",
        ),
        (
            json!({"field": "writer", "type": "boolean", "schema": {"junction_collection": "posts_tags"}}),
            "junction_collection",
        ),
        (users(("on_delete", "SET NULL")), "on_delete"),
        (
            users(("junction_collection", "posts_tags")),
            "junction_collection",
        ),
        // The top-level key counts as well as the one in `schema`, and a relation takes one value for it, not two.
        (
            json!({"field": "writer", "type": "uuid", "schema": {"foreign_key_table": "users"}, "foreign_key_table": "tags"}),
            "foreign_key_table",
        ),
        (
            json!({"field": "writer", "type": "m2o", "schema": {"foreign_key_table": "tags"}, "foreign_key_table": "posts"}),
            "foreign_key_table",
        ),
    ];
    for (body, property) in made {
        let a = send(s, "POST", "/fields/posts", Some(admin), body.clone()).await;
        refused_naming(property, &a.body, a.status);
        let gone = send(s, "GET", "/fields/posts/writer", Some(admin), Value::Null).await;
        assert_eq!(gone.status, 403, "{body}: nothing is made");
    }
    // The same field among the fields of a new collection: refused, and the collection is not made.
    let field = json!({"field": "writer", "type": "string", "schema": {"on_delete": "CASCADE"}});
    let body =
        json!({"collection": "drafts", "fields": [{"field": "title", "type": "string"}, field]});
    let a = send(s, "POST", "/collections", Some(admin), body).await;
    refused_naming("on_delete", &a.body, a.status);
    let gone = send(s, "GET", "/collections/drafts", Some(admin), Value::Null).await;
    assert!(
        gone.status >= 400,
        "the collection is not made: {:?}",
        gone.body
    );
    changes_that_would_be_lost_are_refused(s, admin).await;
    wrong_types_are_bad_requests(s, admin).await;
}

/// A relation-only property that is not text is a wrong type (issue #735): a 400 whose `errors` name the property as it was
/// sent, on a new field and on a change, and nothing is made or changed. This is a step of
/// `relation_properties_on_a_plain_field_are_refused` (the closest test, which sets up the fields), not a test of its own.
async fn wrong_types_are_bad_requests(s: &Services, admin: &str) {
    let sent = [
        (
            "POST",
            "/fields/posts",
            json!({"field": "writer", "type": "m2o", "schema": {"foreign_key_table": 5}}),
            "foreign_key_table",
        ),
        (
            "POST",
            "/fields/posts",
            json!({"field": "writer", "type": "uuid", "related_collection": 5}),
            "related_collection",
        ),
        (
            "PATCH",
            "/fields/posts/tags",
            json!({"meta": {"label": "Changed"}, "related_collection": 5}),
            "related_collection",
        ),
        (
            "PATCH",
            "/fields/posts/owner",
            json!({"schema": {"on_delete": ["CASCADE"]}}),
            "on_delete",
        ),
    ];
    for (method, uri, body, property) in sent {
        let a = send(s, method, uri, Some(admin), body.clone()).await;
        assert_eq!(a.status, 400, "{body}: {:?}", a.body);
        assert_eq!(a.body["code"], "VALIDATION_FAILED", "{:?}", a.body);
        assert_eq!(a.body["errors"][0]["field"], property, "{:?}", a.body);
        assert_eq!(a.body["errors"][0]["code"], "INVALID_VALUE", "{:?}", a.body);
    }
    let gone = send(s, "GET", "/fields/posts/writer", Some(admin), Value::Null).await;
    assert_eq!(gone.status, 403, "nothing is made");
    let tags = ok(s, "GET", "/fields/posts/tags", admin, Value::Null).await;
    assert_ne!(tags["meta"]["label"], "Changed", "nothing is changed");
}

/// The changes `changes_that_would_be_lost_are_refused` sends: the field, the body and the property the 422 names.
fn lost_changes() -> [(&'static str, Value, &'static str); 7] {
    [
        (
            "title",
            json!({"meta": {"label": "Changed"}, "schema": {"foreign_key_table": "tags"}}),
            "foreign_key_table",
        ),
        (
            "owner",
            json!({"meta": {"label": "Changed"}, "schema": {"foreign_key_table": "tags"}}),
            "foreign_key_table",
        ),
        (
            "owner",
            json!({"schema": {"foreign_key_table": "users", "on_delete": "CASCADE"}}),
            "on_delete",
        ),
        // The top-level key is checked too, even when `schema` has a value for it.
        (
            "owner",
            json!({"schema": {"foreign_key_table": "users"}, "foreign_key_table": "tags"}),
            "foreign_key_table",
        ),
        (
            "owner",
            json!({"schema": {"foreign_key_table": null}, "on_delete": "CASCADE"}),
            "on_delete",
        ),
        (
            "tags",
            json!({"meta": {"label": "Changed"}, "schema": {"junction_collection": "comments"}}),
            "junction_collection",
        ),
        // Only `related_collection` is sent, so the 422 names it, not `foreign_key_table` (issue #735).
        (
            "tags",
            json!({"meta": {"label": "Changed"}, "related_collection": "comments"}),
            "related_collection",
        ),
    ]
}

/// A change can not set a relation-only property (the fields API never changes one), so a value other than the one the field
/// has is refused, on a plain field, on the users link and on a relation; the values `GET /fields` gives may be sent back.
async fn changes_that_would_be_lost_are_refused(s: &Services, admin: &str) {
    for (field, change, property) in lost_changes() {
        let uri = format!("/fields/posts/{field}");
        let a = send(s, "PATCH", &uri, Some(admin), change).await;
        refused_naming(property, &a.body, a.status);
        // Refused as a whole: the label sent with it is not saved, and the link is as it was.
        let now = ok(s, "GET", &uri, admin, Value::Null).await;
        assert_ne!(
            now["meta"]["label"], "Changed",
            "{field}: nothing is changed"
        );
        let before = [
            ("title", Value::Null),
            ("owner", json!("users")),
            ("tags", json!("tags")),
        ];
        let target = before
            .iter()
            .find(|(f, _)| *f == field)
            .map(|(_, t)| t.clone());
        assert_eq!(
            Some(now["schema"]["foreign_key_table"].clone()),
            target,
            "{field}"
        );
    }
    // What `GET /fields` gives, sent back, is no change: nulls on a plain field, the users link as it is.
    let back = json!({"schema": {"foreign_key_table": null, "on_delete": null}});
    ok(s, "PATCH", "/fields/posts/title", admin, back).await;
    let owner = ok(s, "GET", "/fields/posts/owner", admin, Value::Null).await;
    let back = json!({"schema": owner["schema"].clone()});
    ok(s, "PATCH", "/fields/posts/owner", admin, back).await;
}

/// A 422 `PROPERTY_NOT_APPLICABLE` whose `errors` name `property` and say why.
pub fn refused_naming(property: &str, problem: &Value, status: u16) {
    assert_eq!(status, 422, "{property}: {problem:?}");
    assert_eq!(problem["code"], "PROPERTY_NOT_APPLICABLE", "{problem:?}");
    let entry = &problem["errors"][0];
    assert_eq!(entry["field"], property, "{problem:?}");
    assert_eq!(entry["code"], "NOT_APPLICABLE", "{problem:?}");
    let message = entry["message"].as_str().unwrap_or_default();
    assert!(
        message.contains(property) && message.contains("relation"),
        "{message}"
    );
}
