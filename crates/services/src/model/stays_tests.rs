//! What Headla makes for the files stays (issue #1447). The closest test, `fields_follow_the_rules` in `mod.rs`, has a project without `files`,
//! and that file is full.

use super::{CollectionPatch, FieldPatch};
use crate::testing::{actions, collection, services};
use headla_core::*;
use serde_json::json;

#[tokio::test]
async fn what_headla_makes_for_the_files_is_not_deleted() {
    let mut fields = crate::files::definition::fields();
    fields.push(Field::new("alt_text", FieldType::String));
    let (s, f) = services(Snapshot {
        collections: vec![collection("articles", vec![]), collection("files", fields)],
        ..Default::default()
    });
    let sys = Caller::system(None);
    for own in headla_core::files::OWN_FIELDS {
        let refused = s.schema.delete_field("files", own, &sys).await;
        assert!(
            matches!(refused, Err(ApiError::InvalidPayload(_))),
            "{own}: {refused:?}"
        );
    }
    let refused = s.schema.delete_collection("files", &sys).await;
    assert!(
        matches!(&refused, Err(ApiError::InvalidPayload(m)) if m.contains("cannot be deleted")),
        "{refused:?}"
    );
    assert!(actions(&f.log).is_empty(), "nothing was changed");
    let added = s.schema.delete_field("files", "alt_text", &sys).await;
    assert!(added.is_ok(), "{added:?}");
    let project = s.schema.delete_collection("articles", &sys).await;
    assert!(project.is_ok(), "{project:?}");
    let done = [
        "delete fields files.alt_text",
        "delete collections articles",
    ];
    assert_eq!(actions(&f.log), done);
}

/// The project of the two tests below: `files` with its own fields as `change` leaves them and one the project added, beside `articles`.
fn project(change: fn(&mut Field)) -> Snapshot {
    let mut fields = crate::files::definition::fields();
    fields.iter_mut().for_each(change);
    fields.push(Field::new("alt_text", FieldType::String));
    Snapshot {
        collections: vec![collection("articles", vec![]), collection("files", fields)],
        ..Default::default()
    }
}

fn unique(on: bool) -> FieldPatch {
    FieldPatch {
        unique: Some(on),
        ..Default::default()
    }
}

fn single() -> CollectionPatch {
    CollectionPatch {
        is_single: Some(true),
        ..Default::default()
    }
}

/// A change of `files` that would stop uploads (issue #1522). The test above deletes; this one changes.
#[tokio::test]
async fn a_change_of_the_files_that_would_stop_uploads_is_refused() {
    let (s, f) = services(project(|_| {}));
    let sys = Caller::system(None);
    let kind = unique(true);
    let refused = s.schema.update_field("files", "type", &kind, &sys).await;
    assert!(
        matches!(&refused, Err(e) if e.field_errors()[0].field == "unique"),
        "{refused:?}"
    );
    let refused = s.schema.update_collection("files", &single(), &sys).await;
    assert!(
        matches!(&refused, Err(e) if e.field_errors()[0].field == "is_single"),
        "{refused:?}"
    );
    assert!(actions(&f.log).is_empty(), "nothing was changed");
}

/// The changes that stop no upload are made (issue #1522): the test above has those that are refused, which leave no entry in the log.
#[tokio::test]
async fn the_look_of_the_files_changes_and_an_option_goes_back_to_what_headla_made() {
    // A project that changed an option before this was refused gets out of it.
    let (s, f) = services(project(|f| {
        f.unique = f.field == "checksum";
        f.required = false;
    }));
    let sys = Caller::system(None);
    let look = FieldPatch {
        label: Some("Kind".into()),
        help_text: Some("What it is".into()),
        control: Some(json!("long-text")),
        place: Some(json!("details")),
        width: Some(json!("full")),
        ..Default::default()
    };
    let needed = FieldPatch {
        required: Some(true),
        ..Default::default()
    };
    for (field, patch) in [
        ("type", &look),
        ("checksum", &unique(false)),
        ("filename", &needed),
        ("alt_text", &unique(true)),
    ] {
        let done = s.schema.update_field("files", field, patch, &sys).await;
        assert!(done.is_ok(), "{field}: {done:?}");
    }
    let done = s
        .schema
        .update_collection("articles", &single(), &sys)
        .await;
    assert!(done.is_ok(), "{done:?}");
    let done = [
        "update fields files.type",
        "update fields files.checksum",
        "update fields files.filename",
        "update fields files.alt_text",
        "update collections articles",
    ];
    assert_eq!(actions(&f.log), done);
}
