//! Tests of the fields the item form shows and where (`rows.rs`).

use super::*;
use crate::app::state::FieldRights;

// The closest test is in `sections.rs`; it cannot be extended, because it groups the fields of one area, and this chooses the area of each
// field (issue #495).
#[test]
fn the_fields_are_split_into_the_writing_column_and_the_details_rail_keeping_the_order_of_the_model(
) {
    use headla_core::Place::{Details, Main};
    let field = |name: &str, place| FieldInfo {
        field: name.into(),
        place,
        ..FieldInfo::default()
    };
    let all = vec![
        field("title", Main),
        field("slug", Main),
        field("status", Details),
        field("body", Main),
        field("views", Details),
    ];
    let (main, rail) = by_place(all);
    let names = |list: &[FieldInfo]| list.iter().map(|f| f.field.clone()).collect::<Vec<_>>();
    assert_eq!(names(&main), ["title", "slug", "body"]);
    assert_eq!(names(&rail), ["status", "views"]);
    let (none, alone) = by_place(vec![field("status", Details)]);
    assert!(
        none.is_empty() && alone.len() == 1,
        "no rail is drawn for a form with no detail"
    );
}

// The closest test is `only_a_field_beside_one_with_a_help_text_gets_its_room` above; it cannot be extended, because it lays the
// shown fields out in rows, and this decides which fields are shown (review of #577).
#[test]
fn a_field_the_person_may_write_and_not_read_is_in_the_form() {
    let field = |name: &str, read: bool, create: bool, update: bool| FieldInfo {
        field: name.into(),
        rights: FieldRights {
            read,
            create,
            update,
        },
        ..FieldInfo::default()
    };
    let info = CollectionInfo {
        fields: vec![
            FieldInfo {
                primary: true,
                ..field("id", true, true, true)
            },
            field("title", true, true, false),
            field("secret_note", false, true, true),
            field("rating", true, false, false),
            field("code", false, false, false),
        ],
        ..CollectionInfo::default()
    };
    let names =
        |new: bool| -> Vec<String> { shown(&info, new).iter().map(|f| f.field.clone()).collect() };
    // A new item: the fields the person may fill in, the write-only note among them.
    assert_eq!(names(true), ["title", "secret_note"]);
    // A saved item: the fields the person may read or change.
    assert_eq!(names(false), ["title", "secret_note", "rating"]);
    // A shown field is typed into only where the person may write it: a new item needs `create`, a saved one `update` (issue #586).
    let rights = |n: &str| info.fields.iter().find(|f| f.field == n).map(|f| f.rights);
    let editable = |n: &str, new: bool| rights(n).is_some_and(|r| r.editable(new));
    assert!(editable("secret_note", true) && editable("secret_note", false));
    assert!(
        !editable("title", false),
        "readable, not updatable: locked on a saved item"
    );
    assert!(editable("title", true));
    assert!(!editable("rating", true) && !editable("rating", false));
    // A field from a schema read without rights, or made by the admin itself, may do everything.
    assert_eq!(FieldInfo::default().rights, FieldRights::default());
    assert!(FieldRights::default().read && FieldRights::default().create);
}

// The closest test is `a_field_the_person_may_write_and_not_read_is_in_the_form` above; it reads the rights of each field, and this
// is the key of a collection whose keys the person gives (issue #509): an input on a new item only.
#[test]
fn a_new_item_of_a_text_collection_asks_for_its_key_first() {
    let info = |id_type: &str| CollectionInfo {
        id_type: id_type.into(),
        fields: vec![
            FieldInfo {
                primary: true,
                readonly: true,
                ..field_named("id")
            },
            field_named("title"),
        ],
        ..CollectionInfo::default()
    };
    let text = info("text");
    let new = shown(&text, true);
    let names: Vec<&str> = new.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(names, ["id", "title"]);
    assert!(new[0].required && !new[0].readonly && !new[0].help_text.is_empty());
    // The key is the ID of the item in the editor's words, with a hint that is a plain sentence, on a row of its own.
    assert_eq!(new[0].label, "ID");
    assert_eq!(new[0].control_options["placeholder"], "Enter an ID");
    assert!(wide(&new[0]) && !wide(&new[1]));
    // Its row is its own, but its box is one column wide, as wide as the text input beside which it would stand (review of #509).
    assert_eq!((grid_class(&new[0]), grid_class(&new[1])), ("own-row", ""));
    let long = FieldInfo {
        control: "markdown".into(),
        ..field_named("body")
    };
    assert_eq!(grid_class(&long), "span-2");
    // A saved item shows its key, read only: it can't be typed into again (review of #509: the page showed no key).
    let saved = shown(&text, false);
    let names: Vec<&str> = saved.iter().map(|f| f.field.as_str()).collect();
    assert_eq!(names, ["id", "title"]);
    assert!(saved[0].readonly && !saved[0].required && wide(&saved[0]));
    assert_eq!(saved[0].label, "ID");
    let made: Vec<String> = shown(&info("uuid4"), true)
        .iter()
        .map(|f| f.field.clone())
        .collect();
    assert_eq!(made, ["title"], "a key Headla makes is not asked for");
}

fn field_named(name: &str) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        ..FieldInfo::default()
    }
}

// The closest test is `a_new_item_of_a_text_collection_asks_for_its_key_first` above; it shows the key input, and this is what the
// save sends from it (issue #509: the self-test found the key left out of the body).
#[test]
fn a_new_item_sends_the_key_typed_for_it_and_nothing_else_does() {
    let info = |id_type: &str| CollectionInfo {
        id_type: id_type.into(),
        ..CollectionInfo::default()
    };
    let form = |key: &str| std::collections::HashMap::from([("id".to_string(), key.to_string())]);
    assert_eq!(
        typed_key(&info("text"), &form(" SKU-1 "), true),
        Some(serde_json::json!("SKU-1"))
    );
    assert_eq!(
        typed_key(&info("text"), &form("SKU-1"), false),
        None,
        "a saved key is never sent"
    );
    assert_eq!(typed_key(&info("text"), &form(""), true), None);
    assert_eq!(typed_key(&info("uuid4"), &form("7"), true), None);
}
