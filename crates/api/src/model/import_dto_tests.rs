//! Reading a model export back (issue #459): each collection keeps its meta and its indexes, each field comes back with what the
//! export wrote (label, delete rule, where a relation with no column reads from), the key is not read twice, and an export that is
//! not one is refused with the property that is wrong.
//!
//! Closest tests: the tests of `field_from_json` through `POST /fields` (`crates/server/tests/relation_only.rs`); they read one new
//! field, and an export holds properties a new field refuses, so this parser has tests of its own.

use super::*;
use serde_json::json;

fn export() -> Value {
    json!({
        "version": 1,
        "collections": [
            {"collection": "posts", "meta": {"id_type": "uuid7", "icon": "file-text", "label": "Blog posts", "group": "Blog",
                "sort": 4, "singular": "Post", "plural": "Posts", "title_field": "title", "is_single": false},
             "indexes": [{"name": "x", "fields": ["title", "rank"], "unique": true}]},
            {"collection": "tags", "meta": {}},
        ],
        "fields": [
            {"collection": "posts", "field": "id", "type": "uuid", "meta": {}, "schema": {"is_primary_key": true}},
            {"collection": "posts", "field": "title", "type": "string", "meta": {"label": "Headline", "required": true},
             "schema": {"foreign_key_column": null, "on_delete": null}},
            {"collection": "posts", "field": "tags", "type": "alias", "meta": {"kind": ["m2m"]},
             "schema": {"foreign_key_table": "tags", "foreign_key_column": "id", "on_delete": "SET NULL",
                "junction_collection": "posts_tags", "junction_field": "posts_id", "related_field": "tags_id"}},
            {"collection": "tags", "field": "main", "type": "integer", "meta": {"kind": ["m2o"]},
             "schema": {"foreign_key_table": "posts", "foreign_key_column": "id", "on_delete": "SET NULL"}},
        ],
        "roles": [], "grants": [],
    })
}

#[test]
fn a_collection_keeps_its_meta_and_indexes_and_its_fields_their_order() {
    let all = export_collections(&export()).expect("read");
    let posts = &all[0];
    assert_eq!(
        (posts.id_type.as_str(), posts.icon.as_str(), posts.sort),
        ("uuid7", "file-text", 4)
    );
    assert_eq!(posts.label.as_deref(), Some("Blog posts"));
    assert_eq!(posts.group.as_deref(), Some("Blog"));
    assert_eq!(
        (posts.singular.as_deref(), posts.plural.as_deref()),
        (Some("Post"), Some("Posts"))
    );
    assert_eq!(posts.title_field.as_deref(), Some("title"));
    assert_eq!(posts.indexes.len(), 1);
    assert!(posts.indexes[0].unique);
    let names: Vec<&str> = posts.fields.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(
        names,
        ["title", "tags"],
        "the key is made by the import, not read"
    );
    assert_eq!(
        all[1].id_type, "",
        "no ID type: the planner makes it a number"
    );
}

#[test]
fn a_field_comes_back_with_what_the_export_wrote() {
    let all = export_collections(&export()).expect("read");
    let title = &all[0].fields[0];
    assert_eq!(title.label.as_deref(), Some("Headline"));
    assert!(title.required);
    let tags = &all[0].fields[1];
    assert_eq!(tags.related_collection.as_deref(), Some("tags"));
    assert_eq!(tags.junction_collection.as_deref(), Some("posts_tags"));
    assert_eq!(tags.junction_field.as_deref(), Some("posts_id"));
    assert_eq!(tags.related_field.as_deref(), Some("tags_id"));
    assert_eq!(
        tags.on_delete, None,
        "the rule of the kind stays the kind's"
    );
    let main = &all[1].fields[0];
    assert_eq!(main.related_collection.as_deref(), Some("posts"));
    assert!(main.field_type.is_relation());
}

// Closest test: `a_field_comes_back_with_what_the_export_wrote` above; it checks what an import keeps as it was written, and this one the
// only switch it corrects, over several fields that would change the order the shared export is checked for.
#[test]
fn a_long_text_of_an_older_export_keeps_its_words_switch_only_where_it_is_searched() {
    let words = |meta: Value| {
        let body = json!({"collections": [{"collection": "posts"}],
            "fields": [{"collection": "posts", "field": "body", "type": "text", "meta": meta}]});
        let all = export_collections(&body).expect("read");
        headla_core::model::import::plan(&all, &Snapshot::default()).expect("planned");
        all[0].fields[0].full_text
    };
    assert!(words(json!({"full_text": true, "searchable": true})));
    assert!(!words(json!({"full_text": false, "searchable": true})));
    assert!(!words(json!({"full_text": true, "searchable": false})));
    let hidden = json!({"full_text": true, "searchable": true, "hidden": true});
    assert!(!words(hidden));
}

#[test]
fn a_delete_rule_is_kept_when_the_kind_offers_it_and_refused_when_not() {
    let mut body = export();
    body["fields"][3]["meta"]["kind"] = json!(["o2o"]);
    body["fields"][3]["schema"]["on_delete"] = json!("CASCADE");
    let all = export_collections(&body).expect("read");
    assert_eq!(all[1].fields[0].on_delete, Some(DeleteRule::Cascade));
    let mut m2o = export();
    m2o["fields"][3]["schema"]["on_delete"] = json!("CASCADE");
    assert!(
        export_collections(&m2o).is_err(),
        "a many-to-one only sets to empty"
    );
}

#[test]
fn what_is_not_an_export_is_refused() {
    for body in [
        json!({}),
        json!({"collections": "posts"}),
        json!({"collections": [{"collection": "posts", "meta": {"sort": 1_i64 << 40}}]}),
        json!({"collections": [{"collection": "posts", "indexes": [{"name": "x"}]}]}),
        json!({"collections": [], "fields": [{"collection": "nowhere", "field": "title", "type": "string"}]}),
        json!({"collections": [{"collection": "posts"}], "fields": [{"collection": "posts", "field": "x", "type": "odd"}]}),
    ] {
        assert!(export_collections(&body).is_err(), "{body} is read");
    }
    let bare =
        export_collections(&json!({"collections": [{"collection": "posts"}]})).expect("read");
    assert!(bare[0].fields.is_empty());
}

/// The answers of an import and of a preview carry every value the service gave, one for one.
/// The closest test is `a_field_comes_back_with_what_the_export_wrote` above; it reads the body, and these turn the answer into the
/// wire shape, a different function with nothing of that setup, so they are a test of their own.
#[test]
fn the_answers_carry_every_value_of_the_service() {
    use headla_core::model::import::Kept;
    use headla_core::model::import_changes::Change;
    let kept = || {
        vec![Kept {
            collection: "tags".into(),
            reason: "another ID type".into(),
        }]
    };
    let wire_kept = vec![wire::KeptCollection {
        collection: "tags".into(),
        reason: "another ID type".into(),
    }];
    let done = imported_wire(Imported {
        collections: vec!["posts".into()],
        kept: kept(),
    });
    assert_eq!(done.collections, ["posts"]);
    assert_eq!(done.kept, wire_kept);
    let change = Change {
        collection: "posts_tags".into(),
        label: "Posts and Tags".into(),
        made: true,
        fields: 2,
        relations: 3,
        indexes: 4,
        link: true,
    };
    let preview = preview_wire(ImportPreview {
        sql: vec!["CREATE TABLE \"posts_tags\"".into()],
        changes: vec![change],
        kept: kept(),
    });
    assert_eq!(preview.sql, ["CREATE TABLE \"posts_tags\""]);
    assert_eq!(
        preview.changes,
        [wire::ModelChange {
            collection: "posts_tags".into(),
            label: "Posts and Tags".into(),
            made: true,
            link: true,
            fields: 2,
            relations: 3,
            indexes: 4,
        }]
    );
    assert_eq!(preview.kept, wire_kept);
    assert!(kept_wire(vec![]).is_empty());
}
