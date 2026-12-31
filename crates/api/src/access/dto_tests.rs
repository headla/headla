//! Tests of the bodies and shapes of roles and grants.

use super::*;
use serde_json::json;

#[test]
fn no_body_sets_the_superuser_flag() {
    let new: Option<NewRoleBody> =
        serde_json::from_value(json!({"name": "Root", "is_superuser": false})).ok();
    // The value the body gave is the one read, so the refusal is about what was sent.
    assert_eq!(new.and_then(|b| b.superuser_given), Some(json!(false)));
    // A body that names the field with null is refused on both routes alike.
    let named_null: Option<NewRoleBody> =
        serde_json::from_value(json!({"name": "Root", "is_superuser": null})).ok();
    assert!(named_null.is_some_and(|b| b.superuser_given.is_some()));
    let unnamed: Option<NewRoleBody> = serde_json::from_value(json!({"name": "Staff"})).ok();
    assert!(unnamed.is_some_and(|b| b.superuser_given.is_none()));
    let patch_null = role_patch(&json!({"is_superuser": null}));
    assert!(matches!(patch_null, Err(ApiError::Invalid(_))));
    let patch = role_patch(&json!({"is_superuser": true}));
    assert!(matches!(patch, Err(ApiError::Invalid(_))));
    assert!(role_patch(&json!({"name": "Staff"})).is_ok());
}

// New test (issue #1182): the closest one, `grant_defaults` below, reads a body; this reads the query string.
#[test]
fn the_holder_is_the_role_of_the_query() {
    let pairs = [("sort", "id"), ("role", "p1")].map(|(k, v)| (k.to_string(), v.to_string()));
    assert_eq!(holder_of(&pairs), Some("p1"));
    assert_eq!(holder_of(&pairs[..1]), None);
}

#[test]
fn grant_defaults() {
    let g: Option<GrantBody> =
        serde_json::from_value(json!({"collection": "a", "privilege": "select"})).ok();
    let asked = g.as_ref().map(GrantBody::asked);
    assert!(asked.is_some_and(|a| (a.collection, a.presets) == ("a", None)));
    assert_eq!(
        g.map(|g| (g.role, g.effect)),
        Some((ANON_ROLE.into(), "allow".into()))
    );
}

// New test: the closest one, `grant_defaults`, reads a request body (`GrantBody`); this one converts a stored grant
// to its wire shape, a different input and output, so the two cannot share a setup.
#[test]
fn grant_wire_carries_every_field() {
    let stored = Grant {
        id: 42,
        role_id: "editor".into(),
        collection: "articles".into(),
        privilege: "update".into(),
        effect: "deny".into(),
        columns: Some(vec!["title".into(), "body".into()]),
        presets: json!({"status": "draft"}).as_object().cloned(),
    };
    let w = grant_wire(&stored);
    let text = (
        w.role.as_str(),
        w.collection.as_str(),
        w.privilege.as_str(),
        w.effect.as_str(),
    );
    assert_eq!((w.id, text), (42, ("editor", "articles", "update", "deny")));
    assert_eq!(
        w.columns,
        Some(vec!["title".to_string(), "body".to_string()])
    );
    assert_eq!(
        grant_json(&stored),
        json!({"id": 42, "role": "editor", "collection": "articles", "privilege": "update",
               "effect": "deny", "columns": ["title", "body"], "presets": {"status": "draft"}})
    );
    let mut plain = stored;
    plain.presets = None;
    assert_eq!(grant_json(&plain).get("presets"), None);
}
