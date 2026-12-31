//! Tests that a shown field's control options name no field the caller may not see (issue #585).
//!
//! The closest test is `model_view_tests::a_shown_field_names_no_hidden_column_or_collection`; it cannot be extended: its file is at
//! 297 of 300 lines and its model has no control options, so the case needs a world of its own.

use super::*;
use crate::decide::tests::grant;
use serde_json::{json, Value};

/// `pages`: `slug` follows `title`; `published` is filled in when `status` becomes `live`; `stamp` watches `slug`.
fn pages() -> Collection {
    let field = |name: &str, kind: FieldType, control: &str, options: Value| {
        let mut f = Field::new(name, kind);
        f.control = Some(control.into());
        f.control_options = options;
        f
    };
    let when = |watched: &str| json!({"set_when_field": watched, "set_when_value": "live"});
    Collection {
        collection: "pages".into(),
        fields: vec![
            Field::new("id", FieldType::String),
            Field::new("title", FieldType::String),
            Field::new("status", FieldType::String),
            field(
                "slug",
                FieldType::String,
                "slug",
                json!({"follows": "title"}),
            ),
            field("published", FieldType::DateTime, "datetime", when("status")),
            field("stamp", FieldType::DateTime, "date", when("slug")),
        ],
        ..Default::default()
    }
}

/// The writer reads `slug`, `published` and `stamp` only; the reader reads every column.
async fn world() -> Option<Access> {
    let mut seen = grant("writer", "pages", "select", "allow");
    seen.columns = Some(["slug", "published", "stamp"].map(String::from).to_vec());
    let role = |user: &str, role: &str| UserRole {
        user_id: user.into(),
        role_id: role.into(),
    };
    let snap = Snapshot {
        collections: vec![pages()],
        grants: vec![seen, grant("reader", "pages", "select", "allow")],
        user_roles: vec![role("w", "writer"), role("r", "reader")],
        ..Default::default()
    };
    Access::build(snap).await.ok()
}

/// The options of `field` as the API sends them to `user`, every default filled in.
async fn options(user: &str, field: &str) -> Value {
    let Some(access) = world().await else {
        panic!("the engine did not build");
    };
    let model = model_view(&access, &access.caller_for(user));
    let pages = model.iter().find(|c| c.collection == "pages");
    pages
        .and_then(|c| c.seen_field(field))
        .map(|f| f.field().control_options_full())
        .unwrap_or_else(|| panic!("{user} sees {field}"))
}

#[tokio::test]
async fn a_slug_that_follows_a_hidden_column_follows_nothing() {
    assert_eq!(options("w", "slug").await["follows"], json!(""));
    // Positive control: a caller that sees the column gets the real key.
    assert_eq!(options("r", "slug").await["follows"], json!("title"));
}

#[tokio::test]
async fn a_date_that_watches_a_hidden_column_loses_the_column_and_the_value_it_waits_for() {
    let published = options("w", "published").await;
    let both = |o: &Value| (o["set_when_field"].clone(), o["set_when_value"].clone());
    assert_eq!(both(&published), (Value::Null, Value::Null));
    // A watched column the caller sees stays, with its value.
    assert_eq!(
        both(&options("w", "stamp").await),
        (json!("slug"), json!("live"))
    );
    assert_eq!(
        both(&options("r", "published").await),
        (json!("status"), json!("live"))
    );
}

/// The help of a field belongs to the field, not to what one caller sees of its collection (issue #1313). The tests above hold the
/// control options; this one needs a junction, which their world has not.
#[tokio::test]
async fn the_order_of_a_junction_has_its_help_for_a_caller_who_does_not_see_the_links() {
    let link = |name: &str| Field::new(name, FieldType::M2o);
    let links = Collection {
        collection: "articles_tags".into(),
        fields: vec![
            Field::new("id", FieldType::Integer),
            link("articles_id"),
            link("tags_id"),
            Field::new("link_order", FieldType::Uuid),
        ],
        indexes: vec![Index {
            name: "pair".into(),
            fields: vec!["articles_id".into(), "tags_id".into()],
            unique: true,
        }],
        ..Default::default()
    };
    let mut seen = grant("writer", "articles_tags", "select", "allow");
    seen.columns = Some(vec!["link_order".into()]);
    let snap = Snapshot {
        collections: vec![links],
        grants: vec![seen],
        user_roles: vec![UserRole {
            user_id: "w".into(),
            role_id: "writer".into(),
        }],
        ..Default::default()
    };
    let Ok(access) = Access::build(snap).await else {
        panic!("the engine did not build");
    };
    let model = model_view(&access, &access.caller_for("w"));
    let keys: Vec<_> = model[0]
        .fields()
        .map(|f| (f.field().field.as_str(), f.help_key()))
        .collect();
    assert_eq!(
        keys,
        [
            ("id", Some("field-help-primary-key")),
            ("link_order", Some("field-help-link-order"))
        ]
    );
    assert!(model[0].indexes.is_empty(), "the pair of links is hidden");
}
