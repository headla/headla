//! The import dialog's reading of a model file (issue #459): what each collection gets in words (a link table says it connects collections), what is not
//! a model export, and the names the toast gives after an import.
//! The closest tests are in `rename_tests.rs` (the lists of a rename's answer); a model file is another input, so these are new.

use super::{detail, export_of, imported_names};
use headla_wire::model_import::ModelChange;

fn change(fields: u32, relations: u32, indexes: u32) -> ModelChange {
    ModelChange {
        collection: "ev_events".into(),
        label: "Events".into(),
        made: true,
        fields,
        relations,
        indexes,
        link: false,
    }
}

#[test]
fn what_a_collection_gets_is_said_in_words_with_only_the_counts_it_has() {
    assert_eq!(detail(&change(2, 1, 0)), "2 fields, 1 link");
    assert_eq!(detail(&change(1, 2, 1)), "1 field, 2 links, 1 quick search");
    assert_eq!(detail(&change(0, 0, 3)), "3 quick searches");
    assert_eq!(detail(&change(0, 0, 0)), "No fields yet");
    let link = ModelChange {
        link: true,
        ..change(0, 2, 1)
    };
    assert_eq!(detail(&link), "Connects: 2 links, 1 quick search");
}

#[test]
fn the_toast_names_what_the_server_imported_by_the_labels_of_the_preview() {
    let preview = vec![change(1, 0, 0), {
        let mut gone = change(1, 0, 0);
        gone.collection = "ev_gone".into();
        gone.label = "Gone".into();
        gone
    }];
    let done = vec!["ev_events".to_string(), "ev_new_one".to_string()];
    assert_eq!(
        imported_names(&done, &preview),
        vec!["Events".to_string(), "ev_new_one".to_string()]
    );
}

#[test]
fn only_a_file_with_a_list_of_collections_is_a_model_export() {
    assert!(export_of(r#"{"version": 1, "collections": []}"#).is_ok());
    for text in [
        "",
        "not json",
        "[]",
        r#"{"collections": "posts"}"#,
        r#"{"version": 1}"#,
    ] {
        assert!(export_of(text).is_err(), "{text:?} is read as a model");
    }
}
