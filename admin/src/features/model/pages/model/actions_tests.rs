//! What a field dialog sends: a new field, a change, or a relation made from a recipe.

use super::*;
use serde_json::{json, Value};

pub(super) fn draft(kind: &str) -> FieldDraft {
    FieldDraft {
        name: " title ".into(),
        kind: kind.into(),
        required: true,
        choices: "draft, live,,".into(),
        control: "dropdown".into(),
        ..FieldDraft::default()
    }
}

/// The change of `d`, a field of a collection of the project.
fn change(d: &FieldDraft, default: Value) -> headla_wire::model_field::FieldChange {
    field_change("posts", d, default)
}

fn body(r: Result<NewRequest, String>) -> FieldBody {
    match r {
        Ok(NewRequest::Field(b)) => *b,
        _ => FieldBody::default(),
    }
}

#[test]
fn a_new_plain_field_has_its_name_type_choices_and_chosen_control() {
    let b = body(new_request("posts", &draft("string"), None));
    assert_eq!(b.field, "title");
    assert_eq!(b.field_type.as_deref(), Some("string"));
    assert_eq!(
        b.meta.set.options.map(|o| o.choices),
        Some(vec!["draft".to_string(), "live".to_string()])
    );
    assert_eq!(b.meta.set.control, Some(Some("dropdown".into())));
    assert_eq!(
        b.meta.set.format,
        Some(None),
        "none chosen is the type's own"
    );
    assert!(b.meta.kind.is_none());
    assert_eq!(
        b.meta.set.place,
        Some(None),
        "no place chosen sends null, so the field follows its control"
    );
    // A collection left in the draft from an earlier relation choice is never sent for a field that is not a relation (issue #516).
    for kind in ["string", "uuid"] {
        let stale = FieldDraft {
            related: "authors".into(),
            ..draft(kind)
        };
        let b = body(new_request("posts", &stale, None));
        assert_eq!(b.schema.and_then(|s| s.foreign_key_table), None, "{kind}");
    }
}

#[test]
fn a_new_relation_field_is_an_integer_that_points_at_its_target() {
    let d = FieldDraft {
        related: "authors".into(),
        ..draft("m2o")
    };
    let b = body(new_request("posts", &d, None));
    assert_eq!(b.field_type.as_deref(), Some("integer"));
    assert_eq!(b.meta.kind, Some(vec!["m2o".to_string()]));
    assert_eq!(
        b.schema.and_then(|s| s.foreign_key_table).as_deref(),
        Some("authors")
    );
}

#[test]
fn a_change_names_neither_the_field_nor_its_type() {
    let d = FieldDraft {
        editing: Some("title".into()),
        ..draft("string")
    };
    // A change is its own shape (issue #820): what it sends has no key, no type and nothing the field holds.
    let b = change(&d, json!("x"));
    let sent = serde_json::to_value(&b).unwrap_or_default();
    assert!(
        sent.get("field").is_none() && sent.get("type").is_none(),
        "{sent}"
    );
    assert!(sent["meta"].get("kind").is_none(), "{sent}");
    assert_eq!(sent["meta"]["required"], json!(true), "{sent}");
    assert_eq!(
        b.schema.and_then(|s| s.default_value),
        Some(Some(json!("x")))
    );
    // Hiding a searched field switches its search off too (a hidden key is never guessed by a search); it can be switched back on after.
    let mut searched = FieldDraft {
        searchable: Some(true),
        ..d
    };
    searched.set_hidden(true);
    assert_eq!(change(&searched, json!(null)).meta.searchable, Some(false));
    searched.set_hidden(false);
    assert_eq!(
        searched.searchable,
        Some(false),
        "showing it again keeps what the switch shows"
    );
    let mut new = draft("string");
    new.set_hidden(true);
    assert_eq!(
        new.searchable, None,
        "a new field follows its default, which is off when hidden"
    );
}

// Closest test: `a_change_names_neither_the_field_nor_its_type` above, which sets up the same change; with these asserts (issue
// #293) it ran over the 50-line limit, so the "Search by words" switch has a test of its own.
#[test]
fn a_change_sends_the_search_by_words_switch_only_for_a_long_text() {
    let d = FieldDraft {
        editing: Some("title".into()),
        full_text: true,
        ..draft("string")
    };
    // Sent as it is for a long text, and off for a type that is not found by its words.
    let body = FieldDraft {
        kind: "text".into(),
        ..d.clone()
    };
    assert_eq!(change(&body, json!(null)).meta.full_text, Some(true));
    assert_eq!(change(&d, json!(null)).meta.full_text, Some(false));
    let mut unsearched = body;
    unsearched.searchable = Some(false);
    let sent = change(&unsearched, json!(null)).meta.full_text;
    assert_eq!(sent, Some(false), "a field that is not searched");
}

#[test]
fn a_recipe_makes_a_relation_and_leaves_out_what_is_empty() {
    let d = FieldDraft {
        related: "posts".into(),
        rel_field: " author ".into(),
        ..draft("o2m")
    };
    match new_request("authors", &d, None) {
        Ok(NewRequest::Relation(r)) => {
            assert_eq!((r.kind.as_str(), r.collection.as_str()), ("o2m", "authors"));
            assert_eq!(r.field.as_deref(), Some("author"));
            assert!(r.junction.is_none() && r.alias.is_none() && r.on_delete.is_none());
        }
        _ => panic!("a one-to-many is a relation"),
    }
}

#[test]
fn a_default_is_read_as_the_type_of_the_field() {
    assert_eq!(parse_default("12", "integer", None), Ok(json!(12)));
    assert_eq!(parse_default(" ", "integer", None), Ok(Value::Null));
    assert!(parse_default("x", "integer", None).is_err());
    // A link's default is a key: a number or a UUID (issue #286).
    let uuid = "0190c0de-0000-7000-8000-000000000042";
    assert_eq!(parse_default("3", "m2o", None), Ok(json!(3)));
    assert_eq!(parse_default(uuid, "m2o", None), Ok(json!(uuid)));
    assert!(parse_default("x y", "m2o", None).is_err());
    // Or a text key, for a link to a text collection (issue #509).
    assert_eq!(parse_default("hall-a", "m2o", None), Ok(json!("hall-a")));
    // A key of the kind of the linked collection only, when that kind is known (issue #977).
    assert_eq!(
        parse_default(
            "acme",
            "m2o",
            Some(headla_core::model::key_kinds::text::kind())
        ),
        Ok(json!("acme"))
    );
    assert!(parse_default(
        "a b",
        "m2o",
        Some(headla_core::model::key_kinds::text::kind())
    )
    .is_err());
    assert!(parse_default(
        "3",
        "m2o",
        Some(headla_core::model::key_kinds::text::kind())
    )
    .is_err());
    assert!(parse_default(
        "acme",
        "m2o",
        Some(headla_core::model::key_kinds::number::kind())
    )
    .is_err());
    assert_eq!(
        parse_default(
            "3",
            "m2o",
            Some(headla_core::model::key_kinds::number::kind())
        ),
        Ok(json!(3))
    );
    assert!(parse_default(
        uuid,
        "m2o",
        Some(headla_core::model::key_kinds::number::kind())
    )
    .is_err());
    assert_eq!(parse_default("yes", "boolean", None), Ok(json!(true)));
    assert_eq!(
        parse_default("{\"a\":1}", "json", None),
        Ok(json!({"a": 1}))
    );
}

// The closest test is `a_default_is_read_as_the_type_of_the_field`, which reads a default with a given kind; it cannot take these
// lines, because it is at the length a function may have, and this checks which kind a draft's link has (issue #1028).
#[test]
fn a_link_default_is_checked_against_the_kind_the_server_gave() {
    // The default of a saved link is checked against the kind the server gave the field, also when the admin does not see the
    // collection it points at; a new link takes the kind of the collection picked (issue #1028).
    use crate::app::state::{CollectionInfo, FieldInfo, Schema};
    let text = headla_core::model::key_kinds::text::kind();
    let hall = FieldInfo {
        field: "hall".into(),
        kind: "m2o".into(),
        related: Some("halls".into()),
        related_key: Some(text),
        ..FieldInfo::default()
    };
    let collection = |name: &str, id_type: &str, fields| CollectionInfo {
        name: name.into(),
        id_type: id_type.into(),
        fields,
        ..CollectionInfo::default()
    };
    let schema = Schema {
        collections: vec![
            collection("bookings", "number", vec![hall.clone()]),
            collection("rooms", "uuid7", vec![]),
        ],
        ..Schema::default()
    };
    let saved = FieldDraft::editing(&hall);
    assert_eq!(link_of(Some(&schema), "bookings", &saved), Some(text));
    let new = FieldDraft {
        related: "rooms".into(),
        ..draft("m2o")
    };
    assert_eq!(
        link_of(Some(&schema), "bookings", &new),
        Some(headla_core::model::key_kinds::uuid::kind())
    );
    assert_eq!(link_of(None, "bookings", &saved), None);
}

// The closest test is `a_change_names_neither_the_field_nor_its_type`; it cannot be extended, because it checks what a change leaves out,
// and this checks the place of the field in the item form (issue #495).
#[test]
fn the_place_of_a_field_is_sent_only_when_it_is_not_the_one_of_its_control() {
    use super::super::presentation::sample::draft_place;
    use crate::app::state::FieldInfo;
    use headla_core::Place::{Details, Main};
    let chosen = FieldDraft {
        place: Some(Main),
        ..draft("string")
    };
    assert_eq!(
        field_body(&chosen, json!(null)).meta.set.place,
        Some(Some("main".into()))
    );
    // A field stored in the rail, whose draft then follows its control to the writing column, must reset the stored place (null).
    assert_eq!(
        field_body(&draft("string"), json!(null)).meta.set.place,
        Some(None)
    );
    // A dropdown is a detail: a field that stands there is an unchanged draft, one that stands in the writing column keeps that choice.
    let field = |place| FieldInfo {
        field: "status".into(),
        kind: "string".into(),
        control: "dropdown".into(),
        place,
        ..FieldInfo::default()
    };
    assert_eq!(FieldDraft::editing(&field(Details)).place, None);
    assert_eq!(FieldDraft::editing(&field(Main)).place, Some(Main));
    // The editor shows the place of the control until one is chosen: a dropdown is a detail, a long text is written.
    assert_eq!(draft_place(&draft("string")), Details);
    let long = FieldDraft {
        control: "long-text".into(),
        ..draft("text")
    };
    assert_eq!(draft_place(&long), Main);
    assert_eq!(
        draft_place(&FieldDraft {
            control: String::new(),
            ..draft("boolean")
        }),
        Details
    );
}
