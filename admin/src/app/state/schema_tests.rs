//! The schema as the admin reads it from the answers of `/collections` and `/fields`.

use super::*;
use headla_wire::model::{Choice, Choices, CollectionMeta, FieldMeta, FieldSchema, Index, Table};

impl CollectionInfo {
    /// A collection `name` whose `fields` are all text, for the tests of the pages that read one (issue #503).
    #[cfg(test)]
    pub fn of_text(name: &str, fields: &[&str]) -> CollectionInfo {
        let field = |name: &&str| FieldInfo {
            field: (*name).into(),
            kind: "string".into(),
            ..Default::default()
        };
        CollectionInfo {
            name: name.into(),
            fields: fields.iter().map(field).collect(),
            ..Default::default()
        }
    }
}

fn field(name: &str, field_type: &str) -> Field {
    Field {
        collection: "posts".into(),
        field: name.into(),
        field_type: field_type.into(),
        meta: FieldMeta {
            control: "text".into(),
            format: "plain".into(),
            ..FieldMeta::default()
        },
        schema: FieldSchema {
            name: name.into(),
            ..FieldSchema::default()
        },
        can_read: true,
        can_create: true,
        can_update: true,
    }
}

#[test]
fn a_field_is_read_with_its_type_choices_and_flags() {
    let mut f = field("state", "string");
    f.meta.required = true;
    f.meta.label = Some("State".into());
    f.meta.options = Some(Choices {
        choices: vec![
            Choice {
                text: "Draft".into(),
                value: "draft".into(),
            },
            // The text the person typed, not the value read as words (issue #438).
            Choice {
                text: "Still going (ACTIVO)".into(),
                value: "in_progress".into(),
            },
            Choice {
                text: "".into(),
                value: "no_text".into(),
            },
        ],
    });
    f.schema.is_unique = true;
    f.can_read = false;
    let info = FieldInfo::from_wire(&f);
    // A field the person may fill in and change, not read (issue #577).
    let rights = crate::app::state::FieldRights {
        read: false,
        create: true,
        update: true,
    };
    assert_eq!(info.rights, rights);
    assert_eq!(
        (info.kind.as_str(), info.title().as_str()),
        ("string", "State")
    );
    assert!(info.required && info.unique && !info.primary);
    assert_eq!(info.choices, ["draft", "in_progress", "no_text"]);
    assert_eq!(info.value_text("in_progress"), "Still going (ACTIVO)");
    assert_eq!(
        info.value_text("no_text"),
        "No text",
        "no text: the value as words"
    );
    assert_eq!(info.value_text("unknown_value"), "Unknown value");
}

#[test]
fn a_type_word_is_one_of_the_field_types_and_an_unknown_one_is_a_short_text() {
    let mut n = field("n", "integer");
    n.meta.formula = Some("a".into());
    assert_eq!(FieldInfo::from_wire(&n).kind, "integer");
    assert_eq!(FieldInfo::from_wire(&n).formula.as_deref(), Some("a"));
    assert_eq!(
        FieldInfo::from_wire(&field("d", "dateTime")).kind,
        "dateTime"
    );
    assert_eq!(FieldInfo::from_wire(&field("x", "sparkle")).kind, "string");
}

#[test]
fn a_relation_is_called_by_its_kind_and_a_filled_in_field_is_automatic() {
    let mut r = field("author", "integer");
    r.meta.kind = Some(vec!["m2o".into()]);
    r.schema.foreign_key_table = Some("people".into());
    let info = FieldInfo::from_wire(&r);
    assert_eq!(info.kind, "m2o");
    assert_eq!(info.related.as_deref(), Some("people"));
    assert!(!info.automatic());
    // A formula saved on a link before issue #1229 gives it no value: the form shows the link as an input, and a save takes it away.
    r.meta.formula = Some("a".into());
    assert_eq!(FieldInfo::from_wire(&r).formula, None);
    // So does a link to a person who signs in (issue #1438).
    let mut owner = field("owner", "uuid");
    owner.meta.formula = Some("a".into());
    assert_eq!(FieldInfo::from_wire(&owner).formula.as_deref(), Some("a"));
    owner.schema.foreign_key_table = Some("users".into());
    assert_eq!(FieldInfo::from_wire(&owner).formula, None);
    // The link knows the kind of key of the collection it points at as the server gives it (issues #509, #1028), also when the
    // admin does not see that collection; a server that names none leaves it unknown.
    assert_eq!(info.related_key, None);
    r.schema.related_key = Some("text".into());
    assert_eq!(
        FieldInfo::from_wire(&r).related_key,
        Some(headla_core::model::key_kinds::text::kind())
    );
    r.schema.related_key = Some("sparkle".into());
    assert_eq!(
        FieldInfo::from_wire(&r).related_key,
        None,
        "a kind this admin does not know"
    );
    let mut d = field("date_created", "dateTime");
    d.meta.kind = Some(vec!["date-created".into()]);
    assert!(FieldInfo::from_wire(&d).automatic());
}

#[test]
fn a_field_without_a_control_or_format_gets_the_plain_ones() {
    let mut f = field("t", "string");
    f.meta.control = String::new();
    f.meta.format = String::new();
    let info = FieldInfo::from_wire(&f);
    assert_eq!(
        (info.control.as_str(), info.format.as_str()),
        ("text", "plain")
    );
    // The place of the field in the item form (issue #495): the server always names it; a missing word is the writing column.
    assert_eq!(info.place, headla_core::Place::Main);
    f.meta.place = "details".into();
    assert_eq!(FieldInfo::from_wire(&f).place, headla_core::Place::Details);
    // The layout of the item form (issue #284): none until chosen; an unknown word is no width, so the field follows its control.
    assert!(info.width.is_none() && info.section.is_none() && !info.collapsible);
    f.meta.width = Some("half".into());
    f.meta.section = Some("Contact".into());
    f.meta.collapsible = true;
    let laid = FieldInfo::from_wire(&f);
    assert_eq!(laid.width, Some(headla_core::Width::Half));
    assert_eq!(
        (laid.section.as_deref(), laid.collapsible),
        (Some("Contact"), true)
    );
    f.meta.width = Some("third".into());
    assert_eq!(FieldInfo::from_wire(&f).width, None);
}

#[test]
fn a_collection_is_read_with_its_label_and_title_field() {
    let c = Collection {
        system: false,
        collection: "blog_posts".into(),
        meta: CollectionMeta {
            title_field: Some("title".into()),
            group: Some("Writing".into()),
            sort: 4,
            singular: Some("Post".into()),
            plural: Some("Posts".into()),
            search_language: "english".into(),
            is_single: true,
            ..CollectionMeta::default()
        },
        schema: Table::default(),
        indexes: vec![Index {
            name: "blog_posts_a_b_1".into(),
            fields: vec!["a".into(), "b".into()],
            unique: false,
        }],
    };
    let info = CollectionInfo::from_wire(&c);
    assert_eq!(info.indexes[0].fields, ["a", "b"]);
    assert_eq!(info.title(), "Blog posts");
    assert_eq!(info.title_field.as_deref(), Some("title"));
    assert_eq!((info.group.as_str(), info.sort), ("Writing", 4));
    assert_eq!(
        (info.singular.as_str(), info.plural.as_str()),
        ("Post", "Posts")
    );
    assert_eq!(info.search_language, "english", "issue #293");
    assert!(info.is_single && info.fields.is_empty());
}

#[test]
fn an_item_is_labelled_by_its_title_field_or_its_first_short_text_or_its_key() {
    let info = CollectionInfo {
        name: "posts".into(),
        title_field: Some("headline".into()),
        fields: vec![FieldInfo::from_wire(&field("title", "string"))],
        ..CollectionInfo::default()
    };
    let item = Item::of([
        ("id", serde_json::json!(7)),
        ("headline", serde_json::json!("Hello")),
        ("title", serde_json::json!("Other")),
    ]);
    assert_eq!(info.label_of(&item), "Hello");
    let plain = CollectionInfo {
        title_field: None,
        ..info.clone()
    };
    assert_eq!(plain.label_of(&item), "Other");
    assert_eq!(plain.label_of(&Item::with_id(7)), "#7");
    let inside = serde_json::json!({"id": 3, "title": "Inner"});
    assert_eq!(plain.label_of_related(&inside), "Inner");
    assert_eq!(plain.label_of_related(&serde_json::json!(3)), "");
    // The key of a text collection is a short text too, but never its label: a link's list names the hall, not `acme` (issue #977).
    let mut key = FieldInfo::from_wire(&field("id", "string"));
    key.primary = true;
    let halls = CollectionInfo {
        title_field: None,
        fields: vec![key, FieldInfo::from_wire(&field("name", "string"))],
        ..info
    };
    let hall = Item::of([
        ("id", serde_json::json!("acme")),
        ("name", serde_json::json!("Acme hall")),
    ]);
    assert_eq!(halls.label_of(&hall), "Acme hall");
}

#[test]
fn a_relation_control_offers_the_limit_it_names_or_two_hundred() {
    let mut f = field("author", "integer");
    assert_eq!(FieldInfo::from_wire(&f).relation_limit(), 200);
    f.meta.control_options = serde_json::json!({"limit": 50});
    assert_eq!(FieldInfo::from_wire(&f).relation_limit(), 50);
}

#[test]
fn a_field_is_read_as_indexed_when_the_server_says_so() {
    let mut f = field("views", "integer");
    assert!(!FieldInfo::from_wire(&f).indexed);
    f.schema.is_indexed = true;
    assert!(FieldInfo::from_wire(&f).indexed);
}

#[test]
fn the_first_collection_for_the_start_page_is_never_the_files() {
    // Issue #1847. No closest test: none of the tests above reads `first_collection`.
    let named = |name: &str| CollectionInfo {
        name: name.into(),
        ..CollectionInfo::default()
    };
    let schema = Schema {
        collections: vec![named("files"), named("articles")],
        counts: Default::default(),
    };
    assert_eq!(schema.first_collection().as_deref(), Some("articles"));
    let only = Schema {
        collections: vec![named("files")],
        counts: Default::default(),
    };
    assert_eq!(only.first_collection(), None);
}
