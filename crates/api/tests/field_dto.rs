//! The field as the fields API gives it and the change it reads (issue #519): `field_wire` and `field_patch` keep the real values,
//! the relation-only properties among them.
//!
//! The closest test is `changes_that_would_be_lost_are_refused` in `crates/server/tests/relation_fields.rs`, which sends these
//! bodies through the whole app. It cannot be extended for this: the merge gate's mutation run (#521) runs only the tests of the
//! crate it changes, so the DTOs of `headla-api` need a test in `headla-api` that reads their values. A field is answered only as a
//! caller's model view gives it (issue #577): here the system's, which sees every field with every right.

use headla_api::model::dto::{field_patch, field_wire};
use headla_core::model::{title_case, Collection, Field, FieldType};
use serde_json::json;

/// `f` as a field of `posts` in the model the system sees.
async fn seen(f: Field) -> headla_wire::model::Field {
    let posts = Collection {
        collection: "posts".into(),
        fields: vec![f],
        ..Default::default()
    };
    let c = headla_testkit::model::seen_by_system(posts)
        .await
        .expect("the engine builds");
    let field = c.fields().next().expect("the field is seen");
    field_wire("posts", field)
}

#[tokio::test]
async fn the_wire_field_shows_the_users_link_as_it_is() {
    let mut f = Field::new("owner", FieldType::from_api("uuid").unwrap());
    f.related_collection = Some("users".into());
    f.label = Some("Owner".into());
    f.required = true;
    let w = seen(f).await;
    assert_eq!(
        (w.collection.as_str(), w.field.as_str()),
        ("posts", "owner")
    );
    assert_eq!(w.field_type, "uuid");
    assert_eq!(w.meta.label.as_deref(), Some("Owner"));
    assert_eq!(
        w.meta.place, "details",
        "the place of its control (issue #495)"
    );
    assert!(w.meta.required);
    assert_eq!(w.schema.name, "owner");
    assert_eq!(w.schema.foreign_key_table.as_deref(), Some("users"));
    assert_eq!(w.schema.foreign_key_column.as_deref(), Some("id"));
    assert_eq!(w.schema.on_delete, None, "the users link is no relation");
    assert!(
        w.can_read && w.can_create && w.can_update,
        "the system may do everything"
    );
}

#[tokio::test]
async fn the_wire_field_shows_the_junction_of_a_many_to_many() {
    let mut f = Field::new("tags", FieldType::from_api("m2m").unwrap());
    f.related_collection = Some("tags".into());
    f.junction_collection = Some("posts_tags".into());
    f.junction_field = Some("post".into());
    let w = seen(f).await;
    assert_eq!(w.meta.kind, Some(vec!["m2m".to_string()]));
    assert_eq!(w.schema.junction_collection.as_deref(), Some("posts_tags"));
    assert_eq!(w.schema.junction_field.as_deref(), Some("post"));
    // The kind of key of the collection a link points at (issue #1028): the one the server reads keys of that collection as, a
    // number for a collection it does not know, and the kind it was given otherwise.
    assert_eq!(w.schema.related_key.as_deref(), Some("number"));
    let mut f = Field::new("hall", FieldType::from_api("m2o").unwrap());
    f.related_collection = Some("halls".into());
    f.related_key = Some(headla_core::model::key_kinds::text::kind());
    assert_eq!(seen(f).await.schema.related_key.as_deref(), Some("text"));
    let plain = seen(Field::new("title", FieldType::from_api("string").unwrap())).await;
    assert_eq!(plain.schema.related_key, None, "a field that is no link");
}

#[tokio::test]
async fn the_wire_field_shows_each_choice_with_its_value_in_words() {
    let mut f = Field::new("state", FieldType::from_api("string").unwrap());
    f.choices = vec!["draft".into(), "in_review".into()];
    let options = seen(f).await.meta.options.expect("the field has choices");
    let shown: Vec<_> = (options.choices.iter())
        .map(|c| (c.value.as_str(), c.text.as_str()))
        .collect();
    let words = title_case("in_review");
    assert_eq!(
        shown,
        [("draft", "Draft"), ("in_review", words.as_str())],
        "the value is sent as it is stored"
    );
}

#[test]
fn the_patch_keeps_the_values_and_the_relation_properties_sent() {
    let body = json!({
        "meta": {"label": "Writer", "required": true, "help_text": "Who wrote it", "place": "main"},
        "schema": {"is_unique": true, "foreign_key_table": "tags", "on_delete": null},
        "junction_field": "tag",
    });
    let p = field_patch(&body).unwrap();
    assert_eq!(p.label.as_deref(), Some("Writer"));
    assert_eq!(p.required, Some(true));
    assert_eq!(p.help_text.as_deref(), Some("Who wrote it"));
    assert_eq!(p.unique, Some(true));
    assert_eq!(p.hidden, None, "what is not sent is no change");
    assert_eq!(p.place, Some(json!("main")));
    assert_eq!(
        field_patch(&json!({"meta": {"place": null}}))
            .unwrap()
            .place,
        Some(json!(null))
    );
    assert_eq!(field_patch(&json!({"meta": {}})).unwrap().place, None);
    // The layout of the item form (issue #284) is read the same way: a word, null to clear, nothing for no change.
    let layout =
        field_patch(&json!({"meta": {"width": "half", "section": null, "collapsible": true}}))
            .unwrap();
    assert_eq!(
        (layout.width, layout.section, layout.collapsible),
        (Some(json!("half")), Some(json!(null)), Some(true))
    );
    let none = field_patch(&json!({"meta": {}})).unwrap();
    assert!(none.width.is_none() && none.section.is_none() && none.collapsible.is_none());
    let sent = [
        ("foreign_key_table", json!("tags")),
        ("junction_field", json!("tag")),
    ];
    assert_eq!(p.relation_properties, sent);
}
