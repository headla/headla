//! Relations, previews and the order of fields in the schema service (issue #4), over the fakes: who may do it, what is
//! refused, that a preview writes nothing, and that every change is recorded in the activity log.

use super::*;
use crate::testing::{actions, services};
use headla_core::model::recipes::RelationRequest;
use headla_core::FieldType;

fn snap() -> Snapshot {
    let c = |name: &str| Collection {
        collection: name.into(),
        fields: vec![
            Field::primary_key(),
            Field::new("title", FieldType::String),
            Field::new("body", FieldType::Text),
        ],
        ..Default::default()
    };
    Snapshot {
        collections: vec![c("posts"), c("tags")],
        ..Default::default()
    }
}

fn request(field: Option<&str>) -> RelationRequest {
    RelationRequest {
        junction_id_type: None,
        collection: "posts".into(),
        related: "tags".into(),
        field: field.map(String::from),
        junction: None,
        ..Default::default()
    }
}

#[tokio::test]
async fn a_relation_is_made_by_the_schema_editor_and_recorded() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let done = s.schema.create_relation("m2m", &request(None), &sys).await;
    assert_eq!(done.ok(), Some(vec!["posts_tags".to_string()]));
    assert_eq!(actions(&f.log), vec!["create relations posts_tags"]);
    let one = s
        .schema
        .create_relation("o2m", &request(Some("post")), &sys)
        .await;
    assert_eq!(one.ok(), Some(vec!["tags".to_string()]));
    assert_eq!(
        actions(&f.log),
        vec!["create relations posts_tags", "create relations tags.post"]
    );
}

#[tokio::test]
async fn only_someone_who_may_change_the_schema_makes_a_relation() {
    let (s, f) = services(snap());
    let refused = s
        .schema
        .create_relation("m2m", &request(None), &Caller::anon())
        .await;
    assert!(matches!(refused, Err(ApiError::Forbidden)));
    let preview = s
        .schema
        .preview_relation("m2m", &request(None), &Caller::anon())
        .await;
    assert!(matches!(preview, Err(ApiError::Forbidden)));
    let order = s
        .schema
        .reorder_fields("posts", &names(&["id", "body", "title"]), &Caller::anon())
        .await;
    assert!(matches!(order, Err(ApiError::Forbidden)));
    assert!(actions(&f.log).is_empty());
}

#[tokio::test]
async fn a_relation_that_is_wrong_changes_nothing() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    for (kind, req) in [
        (
            "m2m",
            RelationRequest {
                junction_id_type: None,
                related: "ghosts".into(),
                ..request(None)
            },
        ),
        ("o2m", request(None)),
        ("m2o", request(Some("title"))),
        ("sideways", request(Some("x"))),
    ] {
        let r = s.schema.create_relation(kind, &req, &sys).await;
        assert!(
            matches!(
                r,
                Err(ApiError::InvalidPayload(_) | ApiError::Invalid(_) | ApiError::NotUnique(_))
            ),
            "{kind}: {r:?}"
        );
    }
    // A long kind is repeated up to 64 characters (issue #1705).
    let kind = "k".repeat(1_000_000);
    let refused = s.schema.create_relation(&kind, &request(None), &sys).await;
    let told = format!("There is no relation kind \"{}…\".", "k".repeat(64));
    assert!(
        refused == Err(ApiError::invalid_payload(told)),
        "not the short refusal"
    );
    assert!(actions(&f.log).is_empty());
}

#[tokio::test]
async fn a_preview_gives_the_sql_and_writes_nothing() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let sql = s
        .schema
        .preview_relation("m2m", &request(None), &sys)
        .await
        .unwrap_or_default();
    assert!(sql[0].starts_with("CREATE TABLE \"posts_tags\""), "{sql:?}");
    let field = Field::new("price", FieldType::Float);
    let sql = s
        .schema
        .preview_field("posts", field, &sys)
        .await
        .unwrap_or_default();
    assert_eq!(
        sql,
        vec!["ALTER TABLE \"posts\" ADD COLUMN \"price\" numeric".to_string()]
    );
    let new = NewCollection {
        id_type: "number".into(),
        search_language: String::new(),
        name: "notes".into(),
        is_single: false,
        icon: String::new(),
        color: String::new(),
        description: String::new(),
        fields: vec![Field::new("text", FieldType::Text)],
    };
    let sql = s
        .schema
        .preview_collection(new, &sys)
        .await
        .unwrap_or_default();
    assert!(sql[0].starts_with("CREATE TABLE \"notes\""), "{sql:?}");
    assert!(sql[0].contains("\"text\" text"), "{sql:?}");
    // A preview is refused for what could not be applied.
    let clash = s
        .schema
        .preview_field("posts", Field::new("title", FieldType::String), &sys)
        .await;
    assert!(matches!(clash, Err(ApiError::NotUnique(_))));
    assert!(actions(&f.log).is_empty(), "a preview is not a change");
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[tokio::test]
async fn fields_are_put_in_a_new_order_that_names_every_field_once() {
    let (s, f) = services(snap());
    let sys = Caller::system(None);
    let ok = s
        .schema
        .reorder_fields("posts", &names(&["id", "body", "title"]), &sys)
        .await;
    assert!(ok.is_ok());
    assert_eq!(actions(&f.log), vec!["update fields posts"]);
    for bad in [
        names(&["id", "body"]),
        names(&["id", "body", "title", "title"]),
        names(&["id", "body", "nope"]),
        names(&[]),
    ] {
        let r = s.schema.reorder_fields("posts", &bad, &sys).await;
        assert!(
            matches!(r, Err(ApiError::InvalidPayload(_))),
            "{bad:?}: {r:?}"
        );
    }
    let ghost = s
        .schema
        .reorder_fields("ghosts", &names(&["id"]), &sys)
        .await;
    assert!(matches!(ghost, Err(ApiError::Forbidden)));
    assert_eq!(
        actions(&f.log).len(),
        1,
        "only the good change was recorded"
    );
}

// The closest test is in `crates/services/tests/one_to_one_rules.rs`: it needs a database, and its order has two invoices.
#[tokio::test]
async fn a_conversion_lists_at_most_20_items_of_each_shared_target() {
    let mut link = Field::new("tag", FieldType::M2o);
    link.related_collection = Some("tags".into());
    let mut snap = snap();
    snap.collections[0].fields.push(link);
    let (s, f) = services(snap);
    let items = (1..=1000).map(Key::Number).collect();
    *f.schema.duplicates.lock().unwrap() = vec![(Key::Number(7), items)];
    let sys = Caller::system(None);
    let done = s.schema.convert_to_one_to_one(("posts", "tag"), None, &sys);
    let first: Vec<String> = (1..=20).map(|n| n.to_string()).collect();
    let said = format!(
        "\"posts.tag\" can not be one-to-one while items share a target: tag 7 is held by items {} and 980 more. Change or clear those links first.",
        first.join(", ")
    );
    assert_eq!(done.await, Err(ApiError::conflict(said)));
}
