//! Data model changes run real DDL: collections, fields (with fill and unique
//! constraints), and removing them again.

use headla_core::{ApiError, Caller, Field, FieldType, Query};
use headla_services::{CollectionPatch, FieldPatch, NewCollection};
use headla_testkit::with_env;
use serde_json::json;

fn new_collection(name: &str) -> NewCollection {
    let mut title = Field::new("title", FieldType::String);
    title.required = true;
    NewCollection {
        description: "Test pages".into(),
        ..NewCollection::numbered(name, vec![title, Field::new("rank", FieldType::Float)])
    }
}

/// The system caller, after it made the collection `pages`.
async fn with_pages(env: &headla_testkit::Env) -> Caller {
    let sys = Caller::system(None);
    let schema = &env.services.schema;
    schema
        .create_collection(new_collection("pages"), &sys)
        .await
        .unwrap();
    sys
}

#[tokio::test]
async fn collections_and_fields_change_the_tables() {
    with_env(false, |env| async move {
        let sys = with_pages(&env).await;
        let schema = &env.services.schema;
        let patch = CollectionPatch {
            title_field: Some(Some("title".into())),
            icon: Some("book-open".into()),
            color: Some("#E8590C".into()),
            singular: Some("Page".into()),
            plural: Some("Pages".into()),
            ..Default::default()
        };
        schema
            .update_collection("pages", &patch, &sys)
            .await
            .unwrap();
        let c = schema.find("pages").await.unwrap();
        assert_eq!(
            (c.icon.as_str(), c.color.as_str(), c.title_field.as_deref()),
            ("book-open", "#E8590C", Some("title"))
        );
        // What one item and several are called (issue #316) are kept in the database and read again.
        assert_eq!(
            (c.singular.as_deref(), c.plural.as_deref()),
            (Some("Page"), Some("Pages"))
        );
        let bad = CollectionPatch {
            color: Some("orange".into()),
            ..Default::default()
        };
        assert!(schema.update_collection("pages", &bad, &sys).await.is_err());
        let items = &env.services.items;
        items
            .create("pages", &json!({"title": "Home", "rank": 1.5}), &sys)
            .await
            .unwrap();
        let mut views = Field::new("views", FieldType::Integer);
        views.default_value = json!(7);
        schema.create_field("pages", views, &sys).await.unwrap();
        let mut made = Field::new("made", FieldType::DateTime);
        made.kind = Some("date-created".into());
        schema.create_field("pages", made, &sys).await.unwrap();
        let (data, _) = items.list("pages", &Query::default(), &sys).await.unwrap();
        assert_eq!(data[0]["views"], 7, "existing rows got the default");
        assert!(data[0]["made"].is_string(), "existing rows got a timestamp");
        schema.delete_field("pages", "rank", &sys).await.unwrap();
        assert!(schema.find("pages").await.unwrap().field("rank").is_none());
        schema.delete_collection("pages", &sys).await.unwrap();
        assert!(schema.find("pages").await.is_err());
    })
    .await;
}

/// Make `title` unique: duplicates are refused; drop the constraint again.
async fn unique_toggle(env: &headla_testkit::Env) {
    let sys = Caller::system(None);
    let (schema, items) = (&env.services.schema, &env.services.items);
    let set = |on: bool| FieldPatch {
        unique: Some(on),
        ..Default::default()
    };
    schema
        .update_field("pages", "title", &set(true), &sys)
        .await
        .unwrap();
    items
        .create("pages", &json!({"title": "Home"}), &sys)
        .await
        .unwrap();
    let dup = items.create("pages", &json!({"title": "Home"}), &sys).await;
    assert!(matches!(dup, Err(ApiError::Duplicate(_))));
    schema
        .update_field("pages", "title", &set(false), &sys)
        .await
        .unwrap();
    assert!(items
        .create("pages", &json!({"title": "Home"}), &sys)
        .await
        .is_ok());
}

#[tokio::test]
async fn unique_constraints_follow_the_field() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        env.services
            .schema
            .create_collection(new_collection("pages"), &sys)
            .await
            .unwrap();
        unique_toggle(&env).await;
    })
    .await;
}

#[tokio::test]
async fn relations_and_refusals() {
    with_env(false, |env| async move {
        let sys = with_pages(&env).await;
        let schema = &env.services.schema;
        let mut parent = Field::new("parent", FieldType::M2o);
        parent.related_collection = Some("pages".into());
        schema.create_field("pages", parent, &sys).await.unwrap();
        let items = &env.services.items;
        let a = items
            .create("pages", &json!({"title": "A"}), &sys)
            .await
            .unwrap();
        let b = items
            .create("pages", &json!({"title": "B", "parent": a}), &sys)
            .await
            .unwrap();
        items.delete("pages", a, &sys).await.unwrap();
        let child = items
            .get("pages", b, &Query::default(), &sys)
            .await
            .unwrap();
        assert!(child["parent"].is_null(), "ON DELETE SET NULL");
        let mut required = Field::new("needed", FieldType::String);
        required.required = true;
        let refused = schema.create_field("pages", required, &sys).await;
        assert!(matches!(refused, Err(ApiError::InvalidPayload(_))));
        assert!(schema
            .create_collection(new_collection("pages"), &sys)
            .await
            .is_err());
        let anon = schema
            .create_collection(new_collection("other"), &Caller::anon())
            .await;
        assert!(matches!(anon, Err(ApiError::Forbidden)));
    })
    .await;
}
