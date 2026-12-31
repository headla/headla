//! Which relation-only properties a field keeps (issue #519): the API tests in `crates/server/tests/relation_fields.rs` send
//! them through the fields API; these pin the rule itself, case by case.

use super::*;
use crate::model::FieldType;
use serde_json::json;

fn field(kind: &str, related: Option<&str>) -> Field {
    let mut f = Field::new("link", FieldType::from_api(kind).unwrap());
    f.related_collection = related.map(String::from);
    f
}

fn refused(body: Value, f: &Field) -> Option<String> {
    refuse_lost(&given(&body), f).err().map(|e| e.to_string())
}

/// The status and the property `errors[0]` names, for a refusal (issue #735: the property as the caller sent it).
fn status_and_field(e: crate::error::ApiError) -> (u16, String) {
    let field = match &e {
        crate::error::ApiError::NotApplicable(f) => f.field.clone(),
        crate::error::ApiError::Invalid(all) => {
            all.first().map(|f| f.field.clone()).unwrap_or_default()
        }
        _ => String::new(),
    };
    (e.status(), field)
}

#[test]
fn nulls_and_other_keys_are_not_given() {
    let body = json!({"schema": {"foreign_key_table": null, "is_unique": true}, "on_delete": null});
    assert!(given(&body).is_empty());
    let body = json!({"related_collection": "tags", "schema": {"junction_field": "x"}});
    let keys: Vec<_> = given(&body).into_iter().map(|(k, _)| k).collect();
    // `related_collection` is another name for `foreign_key_table` (issue #620), but it keeps the name the caller sent, so a
    // refusal names a property the caller sent (issue #735).
    assert_eq!(keys, ["related_collection", "junction_field"]);
}

#[test]
fn a_plain_field_keeps_no_relation_property() {
    let plain = field("string", None);
    let e = refused(json!({"schema": {"foreign_key_table": "tags"}}), &plain).unwrap();
    assert!(e.contains("not a relation"), "{e}");
    assert!(refused(json!({"schema": {"on_delete": "CASCADE"}}), &plain).is_some());
}

#[test]
fn the_users_link_keeps_only_what_it_shows() {
    let link = field("uuid", Some("users"));
    let back = json!({"schema": {"foreign_key_table": "users", "foreign_key_column": "id"}});
    assert_eq!(refused(back, &link), None);
    assert_eq!(refused(json!({"related_collection": "users"}), &link), None);
    for body in [
        json!({"schema": {"foreign_key_table": "tags"}}),
        json!({"schema": {"foreign_key_table": "users", "on_delete": "SET NULL"}}),
        json!({"schema": {"junction_collection": "posts_tags"}}),
    ] {
        let e = refused(body.clone(), &link).unwrap_or_default();
        assert!(e.contains("points at the users"), "{body}: {e}");
    }
}

#[test]
fn a_relation_keeps_its_own_values_and_no_others() {
    let m2o = field("m2o", Some("tags"));
    let same = json!({"schema": {"foreign_key_table": "tags", "on_delete": "SET NULL"}});
    assert_eq!(refused(same, &m2o), None);
    let e = refused(json!({"schema": {"foreign_key_table": "comments"}}), &m2o).unwrap();
    assert!(e.contains("cannot change it"), "{e}");
    assert!(refused(json!({"schema": {"on_delete": "CASCADE"}}), &m2o).is_some());
    // Only `related_collection` is sent, so the refusal names it, not `foreign_key_table` (issue #735).
    let e = refuse_lost(&given(&json!({"related_collection": "comments"})), &m2o).unwrap_err();
    assert_eq!(status_and_field(e), (422, "related_collection".into()));
    assert_eq!(refused(json!({"related_collection": "tags"}), &m2o), None);
    // A value that is not text is a wrong type: a 400 naming the property, on a change and on a new field (issue #735).
    for (body, key) in [
        (
            json!({"schema": {"foreign_key_table": 7}}),
            "foreign_key_table",
        ),
        (json!({"related_collection": 5}), "related_collection"),
        (json!({"schema": {"on_delete": true}}), "on_delete"),
    ] {
        let lost = refuse_lost(&given(&body), &m2o).unwrap_err();
        assert_eq!(status_and_field(lost), (400, key.into()), "{body}");
        let new = refuse_on_new(&given(&body), &field("m2o", None)).unwrap_err();
        assert_eq!(status_and_field(new), (400, key.into()), "{body}");
    }
}

#[test]
fn the_top_level_value_is_checked_even_when_the_schema_has_one() {
    let link = field("uuid", Some("users"));
    let both = json!({"schema": {"foreign_key_table": "users"}, "foreign_key_table": "tags"});
    assert!(refused(both, &link).is_some());
    let null_and_top = json!({"schema": {"foreign_key_table": null}, "on_delete": "CASCADE"});
    assert!(refused(null_and_top, &link).is_some());
    let m2o = field("m2o", Some("tags"));
    let both = json!({"schema": {"foreign_key_table": "tags"}, "foreign_key_table": "comments"});
    assert!(refused(both, &m2o).is_some());
    let same = json!({"schema": {"foreign_key_table": "tags"}, "foreign_key_table": "tags"});
    assert_eq!(refused(same, &m2o), None);
}

#[test]
fn a_new_relation_refuses_two_different_values_for_one_property() {
    let two = json!({"schema": {"foreign_key_table": "tags"}, "foreign_key_table": "comments"});
    let e = refuse_disagreeing(&given(&two)).unwrap_err().to_string();
    assert!(e.contains("foreign_key_table"), "{e}");
    let one = json!({"schema": {"foreign_key_table": "tags"}, "foreign_key_table": "tags"});
    assert!(refuse_disagreeing(&given(&one)).is_ok());
    // The two names of one property disagree just as one name in two places does (issue #620).
    let names = json!({"schema": {"foreign_key_table": "tags"}, "related_collection": "posts"});
    let e = refuse_disagreeing(&given(&names)).unwrap_err().to_string();
    assert!(e.contains("related_collection"), "{e}");
    let e = refuse_disagreeing(&given(&names)).unwrap_err();
    assert_eq!(status_and_field(e), (422, "foreign_key_table".into()));
    // Sent only as `related_collection`, in both places: the 422 names `related_collection` (issue #735).
    let only = json!({"schema": {"related_collection": "tags"}, "related_collection": "posts"});
    let e = refuse_disagreeing(&given(&only)).unwrap_err();
    assert_eq!(status_and_field(e), (422, "related_collection".into()));
    // A number beside a name is a wrong type (400), not two values (422) (issue #735).
    let mixed = json!({"schema": {"foreign_key_table": "tags"}, "related_collection": 5});
    let e = refuse_on_new(&given(&mixed), &field("m2o", Some("tags"))).unwrap_err();
    assert_eq!(status_and_field(e), (400, "related_collection".into()));
}

#[test]
fn a_new_field_points_at_the_target_given_in_any_place_under_either_name() {
    for body in [
        json!({"schema": {"foreign_key_table": "tags"}}),
        json!({"foreign_key_table": "tags"}),
        json!({"related_collection": "tags"}),
        json!({"schema": {"foreign_key_table": null, "related_collection": "tags"}}),
    ] {
        assert_eq!(target(&given(&body)).as_deref(), Some("tags"), "{body}");
    }
    assert_eq!(
        target(&given(&json!({"schema": {"on_delete": "CASCADE"}}))),
        None
    );
}

/// A new relation keeps its target, key column and default delete rule (issue #620); anything else is refused by name.
#[test]
fn a_new_relation_refuses_what_it_would_not_keep() {
    let m2o = field("m2o", Some("tags"));
    let on_new = |body: Value| {
        refuse_on_new(&given(&body), &m2o)
            .err()
            .map(|e| e.to_string())
    };
    let kept = json!({"schema": {"foreign_key_table": "tags", "foreign_key_column": "id", "on_delete": "SET NULL"}});
    assert_eq!(on_new(kept), None);
    for (body, key) in [
        (json!({"schema": {"on_delete": "CASCADE"}}), "on_delete"),
        (
            json!({"junction_collection": "posts_tags"}),
            "junction_collection",
        ),
        (
            json!({"schema": {"junction_field": "tags_id"}}),
            "junction_field",
        ),
        (json!({"related_field": "posts"}), "related_field"),
        (json!({"related_collection": "posts"}), "related_collection"),
    ] {
        let e = on_new(body.clone()).unwrap_or_default();
        assert!(
            e.contains(key) && e.contains("is made without"),
            "{body}: {e}"
        );
        let refusal = refuse_on_new(&given(&body), &m2o).unwrap_err();
        assert_eq!(status_and_field(refusal), (422, key.into()), "{body}");
    }
    let plain = field("string", None);
    let e = refuse_on_new(&given(&json!({"on_delete": "CASCADE"})), &plain).unwrap_err();
    assert!(e.to_string().contains("not a relation"), "{e}");
}

/// A one-to-many and a many-to-many read their values from these three properties, so each is reported as the field has it,
/// a field read from `GET /fields` can be sent back, and another value is refused.
#[test]
fn the_link_properties_of_a_field_are_reported() {
    let mut f = field("m2m", Some("tags"));
    f.related_field = Some("post".into());
    f.junction_collection = Some("posts_tags".into());
    f.junction_field = Some("tag".into());
    assert_eq!(shown(&f, "related_field").as_deref(), Some("post"));
    assert_eq!(
        shown(&f, "junction_collection").as_deref(),
        Some("posts_tags")
    );
    assert_eq!(shown(&f, "junction_field").as_deref(), Some("tag"));
    let back = json!({"schema": {"related_field": "post", "junction_collection": "posts_tags", "junction_field": "tag"}});
    assert_eq!(refused(back, &f), None);
    assert!(refused(json!({"schema": {"junction_field": "label"}}), &f).is_some());
}
