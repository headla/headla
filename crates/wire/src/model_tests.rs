//! Tests of the wire form of the model.

use super::*;
use crate::recorded::round_trip;

/// What the server answered, recorded.
const COLLECTION: &str = r##"{"collection":"posts","system":false,"meta":{"collection":"posts","icon":"file-text","color":"#2e7d6b","description":"Articles","is_single":false,"id_type":"uuid4","title_field":"title","label":"Posts","singular":"Post","plural":"Posts","search_language":"english","hidden":false},"schema":{"name":"posts"},"indexes":[{"name":"posts_status_views_1a2b3c4d","fields":["status","views"]}]}"##;
const FIELD: &str = r#"{"collection":"posts","field":"title","type":"string","meta":{"required":true,"readonly":false,"hidden":false,"searchable":true,"full_text":false,"help_text":"","label":null,"place":"main","width":null,"section":null,"collapsible":false,"kind":null,"options":null,"control":"text","control_options":{"placeholder":""},"format":"plain","format_options":{}},"schema":{"name":"title","is_primary_key":false,"has_auto_increment":false,"is_nullable":false,"is_unique":false,"is_indexed":false,"default_value":null,"foreign_key_table":null,"foreign_key_column":null,"on_delete":null,"related_field":null,"junction_collection":null,"junction_field":null},"can_read":false,"can_create":true,"can_update":true}"#;
const CHOICES: &str = r#"{"collection":"posts","field":"state","type":"string","meta":{"required":false,"readonly":false,"hidden":false,"searchable":true,"full_text":true,"help_text":"","label":"State","place":"details","width":"half","section":"Contact","collapsible":true,"kind":["m2o"],"options":{"choices":[{"text":"Draft","value":"draft"},{"text":"Live","value":"live"}]},"control":"dropdown","control_options":{},"format":"badge","format_options":{}},"schema":{"name":"state","is_primary_key":false,"has_auto_increment":false,"is_nullable":true,"is_unique":false,"is_indexed":true,"default_value":"draft","foreign_key_table":"authors","foreign_key_column":"id","on_delete":"SET NULL","related_field":null,"junction_collection":null,"junction_field":null,"related_key":"text"},"can_read":true,"can_create":true,"can_update":true}"#;
const RELATION: &str = r#"{"collection":"posts","field":"author","related_collection":"authors","schema":{"on_delete":"SET NULL"}}"#;
const RENAMED: &str = r#"{"impact":{"relations":["posts.author points at authors"],"grants":[],"column_grants":[],"row_policies":[],"other":["The old key keeps working for 30 days."]},"made":null}"#;

#[test]
fn a_collection_is_read_and_written_as_the_server_wrote_it() {
    let c: Collection = round_trip(COLLECTION);
    assert_eq!(c.meta.title_field.as_deref(), Some("title"));
    assert!(!c.system);
    let own: Collection = round_trip(&COLLECTION.replace(r#""system":false"#, r#""system":true"#));
    assert!(own.system, "a collection of Headla itself (issue #1378)");
    assert_eq!(c.meta.search_language, "english", "issue #293");
    assert_eq!(
        c.meta.id_type, "uuid4",
        "the ID type of the items (issue #286)"
    );
    assert_eq!(c.schema.name, "posts");
    assert_eq!(c.indexes[0].fields, ["status", "views"]);
}

#[test]
fn a_field_is_read_and_written_as_the_server_wrote_it() {
    let f: Field = round_trip(FIELD);
    assert_eq!(f.field_type, "string");
    assert_eq!(
        f.meta.place, "main",
        "where the item form puts the field (issue #495)"
    );
    assert!(f.meta.required && f.meta.kind.is_none() && f.schema.default_value.is_null());
    // A field the caller may create and update but not read (issue #577).
    assert!(!f.can_read && f.can_create && f.can_update);
    let c: Field = round_trip(CHOICES);
    assert_eq!(c.meta.options.map(|o| o.choices.len()), Some(2));
    assert_eq!(c.meta.kind, Some(vec!["m2o".to_string()]));
    assert_eq!(c.meta.place, "details");
    // The layout of the item form (issue #284): none until chosen, else a width and a heading that may fold.
    assert!(f.meta.width.is_none() && f.meta.section.is_none() && !f.meta.collapsible);
    assert_eq!(c.meta.width.as_deref(), Some("half"));
    assert_eq!(
        (c.meta.section.as_deref(), c.meta.collapsible),
        (Some("Contact"), true)
    );
    assert!(!f.meta.full_text && c.meta.full_text, "issue #293");
    assert_eq!(c.schema.foreign_key_table.as_deref(), Some("authors"));
    // The kind of key of the collection a link points at, as the server knows it (issue #1028); none for a field that is no link.
    assert_eq!(c.schema.related_key.as_deref(), Some("text"));
    assert_eq!(f.schema.related_key, None);
}

#[test]
fn a_relation_the_preview_and_a_rename_are_read_as_recorded() {
    let r: Relation = round_trip(RELATION);
    assert_eq!(r.related_collection.as_deref(), Some("authors"));
    let sql: SqlPreview = round_trip(r#"{"sql":["CREATE TABLE posts (id bigserial)"]}"#);
    assert_eq!(sql.sql.len(), 1);
    let renamed: Renamed = round_trip(RENAMED);
    assert_eq!(renamed.impact.relations.len(), 1);
    assert!(renamed.made.is_none());
}

/// Review of #718 (#829): the rename answer names what it made, a collection or a field, as the typed shape.
#[test]
fn a_rename_names_the_collection_or_the_field_it_made() {
    let made = |item: &str| RENAMED.replace(r#""made":null"#, &format!(r#""made":{item}"#));
    let renamed: Renamed = round_trip(&made(COLLECTION));
    let Some(RenamedItem::Collection(c)) = renamed.made else {
        panic!("a collection: {:?}", renamed.made);
    };
    assert_eq!(c.meta.id_type, "uuid4");
    let renamed: Renamed = round_trip(&made(FIELD));
    let Some(RenamedItem::Field(f)) = renamed.made else {
        panic!("a field: {:?}", renamed.made);
    };
    assert_eq!(
        (f.collection.as_str(), f.field.as_str()),
        ("posts", "title")
    );
    let wrong = serde_json::from_str::<Renamed>(&made(r#"{"field":"title"}"#));
    assert!(wrong.is_err(), "a field without its parts is no field");
}

/// Review of #718 (#829): a made or converted relation, and the model export, are wire shapes the handlers build; each writes
/// the answer the server sent before it was typed (recorded).
#[test]
fn a_made_relation_and_the_model_export_are_written_as_the_server_wrote_them() {
    let made = MadeRelation {
        kind: "m2o".into(),
        collections: vec!["posts".into()],
    };
    let recorded = r#"{"kind":"m2o","collections":["posts"]}"#;
    assert_eq!(serde_json::to_string(&made).unwrap(), recorded);
    let collection: Collection = serde_json::from_str(COLLECTION).unwrap();
    let field: Field = serde_json::from_str(FIELD).unwrap();
    let export = crate::model_import::ModelExport {
        version: 1,
        collections: vec![collection],
        fields: vec![field],
        indexes: vec![crate::model_import::ExportedIndex {
            collection: "posts".into(),
            name: "posts_status_views_1a2b3c4d".into(),
            fields: vec!["status".into(), "views".into()],
        }],
        roles: vec![],
        access_policies: vec![],
        grants: vec![],
    };
    let written = serde_json::to_value(&export).unwrap();
    let mut keys: Vec<&String> = written.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "access_policies",
            "collections",
            "fields",
            "grants",
            "indexes",
            "roles",
            "version"
        ]
    );
    assert_eq!(
        written["collections"][0],
        serde_json::from_str::<Value>(COLLECTION).unwrap()
    );
    assert_eq!(
        written["indexes"][0]["fields"],
        serde_json::json!(["status", "views"])
    );
}
