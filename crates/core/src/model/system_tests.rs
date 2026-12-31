//! Tests of the list of system collections. The closest test, `collection_names` in `names.rs`, holds the names a new collection may take;
//! these hold the routes and the refusal, which that file knows nothing of.

use super::*;
use crate::files::{is_own_field, OWN_FIELDS};
use crate::model::rename::{check, Change};
use crate::model::{Collection, Field, FieldType, Snapshot};

#[test]
fn a_system_collection_has_its_own_route_and_a_projects_collection_has_none() {
    assert_eq!(system_route("files"), Some("/files"));
    assert_eq!(system_route("row_policies"), Some("/policies"));
    assert_eq!(system_route("articles"), None);
    assert!(is_system("files") && !is_system("articles") && !is_system("site_settings"));
}

// A project may have a collection that got its name before the name was reserved: it is the project's, and `files` is not (issue #1470).
#[test]
fn a_collection_of_the_project_with_a_reserved_name_has_to_be_renamed() {
    for name in ["settings", "jobs", "users"] {
        assert!(must_be_renamed(name), "{name}");
    }
    for name in ["files", "articles", "site_settings"] {
        assert!(!must_be_renamed(name), "{name}");
    }
}

#[test]
fn the_names_of_the_list_are_in_order_and_stand_once() {
    let names: Vec<&str> = SYSTEM_COLLECTIONS.iter().map(|(name, _)| *name).collect();
    assert!(names.windows(2).all(|w| w[0] < w[1]), "{names:?}");
}

#[test]
fn system_names_and_the_names_of_headlas_tables_are_reserved() {
    for name in ["files", "webhooks", "headla_devices", "_sqlx_migrations"] {
        assert!(is_reserved(name), "{name}");
    }
    for name in ["articles", "devices", "my_headla_notes"] {
        assert!(!is_reserved(name), "{name}");
    }
}

#[test]
fn the_refusal_of_items_names_the_route() {
    let refused = items_refusal("files");
    assert!(
        matches!(&refused, Some(ApiError::RouteNotFound(m)) if m.contains("\"files\"") && m.contains("through /files.")),
        "{refused:?}"
    );
    assert!(items_refusal("articles").is_none());
}

// The closest test, the table in `rename/check_tests.rs`, renames in a project without `files` and stands in a file that is full.
#[test]
fn files_keeps_its_name_and_a_project_renames_a_collection_that_has_a_reserved_one() {
    let named = |name: &str| Collection {
        collection: name.into(),
        ..Default::default()
    };
    let snap = Snapshot {
        collections: vec![named("files"), named("settings")],
        ..Default::default()
    };
    let to_media = |old: &str| Change::Collection {
        old: old.into(),
        new: "media".into(),
    };
    let refused = check(&snap, &to_media("files"), 0);
    assert!(
        matches!(&refused, Err(ApiError::InvalidPayload(m)) if m.contains("\"files\"") && m.contains("cannot be renamed")),
        "{refused:?}"
    );
    // A collection of the project that got the name before it was reserved: a rename is its way out.
    assert!(check(&snap, &to_media("settings"), 0).is_ok());
    assert!(collection_stays("files") && !collection_stays("settings"));
    // The fields every file has are told from those a project adds, which are its own to change.
    assert!(is_own_field("title") && is_own_field("storage") && !is_own_field("alt_text"));
}

// The test above holds the name of the collection; this one goes over its fields, which need a project with fields.
#[test]
fn the_fields_every_file_has_keep_their_names_and_a_project_renames_its_own() {
    let with = |name: &str, fields: &[&str]| Collection {
        collection: name.into(),
        fields: fields
            .iter()
            .map(|f| Field::new(f, FieldType::String))
            .collect(),
        ..Default::default()
    };
    let files: Vec<&str> = OWN_FIELDS.into_iter().chain(["alt_text"]).collect();
    let snap = Snapshot {
        collections: vec![with("files", &files), with("articles", &["title"])],
        ..Default::default()
    };
    let rename = |collection: &str, old: &str| {
        let change = Change::Field {
            collection: collection.into(),
            old: old.into(),
            new: "renamed".into(),
        };
        check(&snap, &change, 0)
    };
    for own in OWN_FIELDS.into_iter().filter(|f| *f != "id") {
        let refused = rename("files", own);
        assert!(
            matches!(&refused, Err(ApiError::InvalidPayload(m)) if m.contains(&format!("\"{own}\"")) && m.contains("cannot be renamed")),
            "{own}: {refused:?}"
        );
    }
    assert!(rename("files", "alt_text").is_ok());
    assert!(
        rename("articles", "title").is_ok(),
        "a field of the project with the same name"
    );
    // Headla fills these in itself, so no request writes them (merge gate of #1313): the name and how the value is made.
    let made = crate::files::definition::fields();
    let filled = made.iter().filter(|f| f.readonly);
    let filled: Vec<_> = filled
        .map(|f| (f.field.as_str(), f.kind.as_deref().unwrap_or_default()))
        .collect();
    let facts = ["type", "size", "width", "height", "checksum"].map(|name| (name, ""));
    let kinds = [
        ("storage", "uuid"),
        ("uploaded_by", "user-created"),
        ("date_created", "date-created"),
    ];
    assert_eq!(filled, [&facts[..], &kinds[..]].concat());
}
