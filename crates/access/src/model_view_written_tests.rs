//! The answer to a change of the model (issue #743): the caller's model view of the collection it wrote, with the fields the write
//! named. The closest test is `model_view_tests::whoever_may_read_the_model_sees_all_of_it_with_their_own_rights`; it cannot be
//! extended, because it reads the model as a reader sees it, and this is the answer to a change by someone who may not read it (review
//! of #577). This test was in `model_view_tests.rs` and moved here when that file passed 300 lines.

use super::tests::{rights, row, world};
use super::*;

#[tokio::test]
async fn whoever_changed_the_model_sees_the_collection_they_wrote_and_nothing_more() {
    let Some(access) = world().await else {
        panic!("the engine did not build");
    };
    let maker = access.caller_for("m");
    // The maker uses no item: the model view is empty. The collection it wrote is answered (issue #743) with no field, or with the
    // field the write named, with its rights (none).
    assert!(model_view(&access, &maker).is_empty());
    let bare = written_view(&access, &maker, "staff", "insert", &[]);
    assert_eq!(
        (
            bare.as_ref().map(|c| c.collection.as_str()),
            rights(bare.as_ref())
        ),
        (Some("staff"), vec![])
    );
    let made = written_view(&access, &maker, "staff", "insert", &["email"]);
    assert_eq!(rights(made.as_ref()), [row("email", false, false, false)]);
    // The writer's column lists do not cover `body`: a write that does not name it shows neither it, nor the title field or the index
    // made of it (issue #743).
    let writer = access.caller_for("w");
    let Some(a) = written_view(&access, &writer, "articles", "insert", &[]) else {
        panic!("the articles are answered");
    };
    assert!(!rights(Some(&a)).iter().any(|r| r.0 == "body"));
    assert!(rights(Some(&a)).contains(&row("secret_note", false, true, true)));
    let indexes: Vec<&str> = a.indexes.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        (a.title_field.as_deref(), indexes),
        (None, vec!["by_title"])
    );
    // A write that names `body` shows it with the writer's rights, and a link still names no collection the writer may not see.
    let Some(b) = written_view(&access, &writer, "articles", "insert", &["body"]) else {
        panic!("the articles are answered");
    };
    assert!(rights(Some(&b)).contains(&row("body", false, false, false)));
    assert_eq!(
        b.field("editor").and_then(|f| f.related_collection.clone()),
        None
    );
    // Only a new field is named: a change of an existing field names nothing, so it never shows a field the caller may not see,
    // whatever it passes (review of #743).
    let Some(u) = written_view(&access, &writer, "articles", "update", &["body"]) else {
        panic!("the articles are answered");
    };
    assert!(!rights(Some(&u)).iter().any(|r| r.0 == "body"));
    // The right to change the model is the one that was used: an update the maker may not make shows it nothing more.
    assert!(written_view(&access, &maker, "staff", "update", &[]).is_none());
    assert!(written_view(&access, &maker, "missing", "insert", &[]).is_none());
}

/// `pages` links to itself (`parent`) and to `people`; the maker holds only the right to add to the model, no grant on either.
async fn pages_world() -> Option<Access> {
    let mut parent = Field::new("parent", FieldType::M2o);
    parent.related_collection = Some("pages".into());
    let mut author = Field::new("author", FieldType::M2o);
    author.related_collection = Some("people".into());
    let pages = Collection {
        collection: "pages".into(),
        fields: vec![Field::new("id", FieldType::String), parent, author],
        ..Default::default()
    };
    let people = Collection {
        collection: "people".into(),
        fields: vec![Field::new("id", FieldType::String)],
        ..Default::default()
    };
    let snap = Snapshot {
        collections: vec![pages, people],
        grants: vec![crate::decide::tests::grant(
            "maker",
            "headla:schema",
            "insert",
            "allow",
        )],
        user_roles: vec![UserRole {
            user_id: "m".into(),
            role_id: "maker".into(),
        }],
        ..Default::default()
    };
    Access::build(snap).await.ok()
}

// Closest test: `whoever_changed_the_model_sees_the_collection_they_wrote_and_nothing_more`; it cannot be extended, because its world
// has no link to the collection written by a caller with no grant on it, and adding one to `staff` changes what the system sees there,
// which `model_view_tests` asserts.
#[tokio::test]
async fn the_collection_just_written_stays_named_by_its_own_links_and_no_other_hidden_one() {
    let Some(access) = pages_world().await else {
        panic!("the engine did not build");
    };
    let maker = access.caller_for("m");
    assert!(model_view(&access, &maker).is_empty());
    let Some(p) = written_view(&access, &maker, "pages", "insert", &["parent", "author"]) else {
        panic!("the pages are answered");
    };
    // Only the named fields are shown; the link to the written collection keeps its name, the one to `people` (not written, no
    // grant) names nothing.
    assert_eq!(
        rights(Some(&p)),
        [
            row("parent", false, false, false),
            row("author", false, false, false)
        ]
    );
    let far = |name: &str| p.field(name).and_then(|f| f.related_collection.clone());
    assert_eq!((far("parent"), far("author")), (Some("pages".into()), None));
}
