//! Registry completeness over the real tree. A control or a format is complete when its id is in the
//! registry of the code, in a module of the server (`crates/core/src/presentation/<family>/`), in a module
//! of the admin (`admin/src/presentation/<family>/`) with a gallery entry, and under a heading of the
//! generated reference page (`docs/reference/<family>.md`). Removing any one part makes a test fail and
//! name the part. The reference pages are written from the registries; after a change run
//! `cargo test -p headla-arch --test registries -- --ignored bless`.

use headla_arch::id_types_doc;
use headla_arch::reference::{
    access_rules_page, controls_page, events_page, formats_page, relations_page,
};
use headla_arch::registries::{entry_ids, headings, headings_under, problems, with_gallery};
use headla_arch::source_scan::root;
use headla_core::presentation::{controls, formats};
use std::collections::BTreeSet;
use std::fs;

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn family_problems(
    family: &str,
    code: BTreeSet<String>,
    core: &str,
    admin: &str,
    page: &str,
) -> Vec<String> {
    problems(
        family,
        &code,
        &[
            ("server module", entry_ids(core)),
            ("admin module", entry_ids(admin)),
            ("admin gallery entry", with_gallery(admin)),
            ("heading in the reference page", headings(page)),
        ],
    )
}

#[test]
fn every_control_is_complete() {
    let code: BTreeSet<String> = controls::shared().ids().map(String::from).collect();
    let found = family_problems(
        "control",
        code,
        "crates/core/src/presentation/controls",
        "admin/src/presentation/controls",
        "docs/reference/controls.md",
    );
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn every_format_is_complete() {
    let code: BTreeSet<String> = formats::shared().ids().map(String::from).collect();
    let found = family_problems(
        "format",
        code,
        "crates/core/src/presentation/formats",
        "admin/src/presentation/formats",
        "docs/reference/formats.md",
    );
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// A relation kind is complete with a description on the server and the SQL in the database crate (issue #197).
#[test]
fn every_relation_kind_is_complete() {
    use headla_core::model::relations;
    let code: BTreeSet<String> = relations::shared().ids().map(String::from).collect();
    let found = problems(
        "relation kind",
        &code,
        &[
            (
                "server module",
                entry_ids("crates/core/src/model/relations"),
            ),
            (
                "database module",
                entry_ids("crates/db/src/repositories/model/relations"),
            ),
            (
                "heading in the reference page",
                headings_under("docs/reference/relations.md", "## Kinds", "### "),
            ),
        ],
    );
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// A relation recipe is complete with a plan on the server, a view with a gallery entry in the admin and a heading in
/// the generated page (issue #4).
#[test]
fn every_relation_recipe_is_complete() {
    use headla_core::model::recipes;
    let code: BTreeSet<String> = recipes::shared().ids().map(String::from).collect();
    let found = problems(
        "relation recipe",
        &code,
        &[
            ("server module", entry_ids("crates/core/src/model/recipes")),
            (
                "admin module",
                entry_ids("admin/src/presentation/relations"),
            ),
            (
                "admin gallery entry",
                with_gallery("admin/src/presentation/relations"),
            ),
            (
                "heading in the reference page",
                headings_under("docs/reference/relations.md", "## Recipes", "### "),
            ),
        ],
    );
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// A sign-in method is complete with a module in the services crate (the method itself, the source of the list), a folder in the
/// admin (`features/auth/methods/<id>`: the view of the sign-in page and the account page) and a gallery entry (issue #202).
#[test]
fn every_sign_in_method_is_complete() {
    let code = entry_ids("crates/services/src/auth/methods");
    assert!(
        code.contains("password"),
        "the password method is the one that is always there"
    );
    let found = problems(
        "sign-in method",
        &code,
        &[
            ("admin folder", entry_ids("admin/src/features/auth/methods")),
            (
                "admin gallery entry",
                with_gallery("admin/src/features/auth/methods"),
            ),
        ],
    );
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// An ID type is complete with a module in core (`core/src/model/id_types/<id>.rs`: the kind of key and how a new one is made) and a
/// file in the admin (`features/model/id_types/<id>.rs`: its name in the New collection form and its line of help; issue #286).
#[test]
fn every_id_type_has_an_admin_view() {
    let code = entry_ids("crates/core/src/model/id_types");
    assert!(code.contains("uuid4"), "the default ID type is there");
    let admin = entry_ids("admin/src/features/model/id_types");
    let found = problems("ID type", &code, &[("admin file", admin)]);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn a_method_of_the_server_without_an_admin_view_or_a_gallery_entry_is_found() {
    let server: BTreeSet<String> = ["password", "passkey", "oidc"].map(String::from).into();
    let folders: BTreeSet<String> = ["password", "oidc"].map(String::from).into();
    let galleries: BTreeSet<String> = ["password"].map(String::from).into();
    let found = problems(
        "sign-in method",
        &server,
        &[
            ("admin folder", folders),
            ("admin gallery entry", galleries),
        ],
    );
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(
        !found.iter().any(|l| l.contains("`password`")),
        "the complete method is not reported"
    );
    assert!(found
        .iter()
        .any(|l| l.contains("passkey") && l.contains("admin folder")));
    assert!(found
        .iter()
        .any(|l| l.contains("oidc") && l.contains("admin gallery entry")));
}

#[test]
fn the_reference_pages_are_what_the_registries_say() {
    for (path, page) in [
        ("docs/reference/controls.md", controls_page()),
        ("docs/reference/formats.md", formats_page()),
        ("docs/reference/events.md", events_page()),
        ("docs/reference/relations.md", relations_page()),
        ("docs/reference/access-rules.md", access_rules_page()),
    ] {
        let written = fs::read_to_string(root().join(path)).unwrap_or_default();
        assert!(
            written == page,
            "{path} is out of date: run cargo test -p headla-arch --test registries -- --ignored bless"
        );
    }
}

/// The table of ID types in `docs/data-model.md` lists exactly the ID types of the registry, with the rows the registry writes (#975).
#[test]
fn the_id_type_table_of_the_docs_is_what_the_registry_says() {
    let page = fs::read_to_string(root().join("docs/data-model.md")).unwrap_or_default();
    let table = id_types_doc::table_of_tree().unwrap_or_else(|problems| panic!("{problems}"));
    let written = id_types_doc::marked(&page);
    assert!(
        written == Some(table.as_str()),
        "the ID type table of docs/data-model.md is out of date or has no markers: run cargo test -p headla-arch --test registries -- --ignored bless"
    );
}

/// Write the reference pages from the registries. Run on purpose after adding or changing an entry.
#[test]
#[ignore = "writes docs/reference; run it on purpose after a change to a control or a format"]
fn bless() {
    let dir = root().join("docs/reference");
    assert!(fs::create_dir_all(&dir).is_ok());
    assert!(fs::write(dir.join("controls.md"), controls_page()).is_ok());
    assert!(fs::write(dir.join("formats.md"), formats_page()).is_ok());
    assert!(fs::write(dir.join("events.md"), events_page()).is_ok());
    assert!(fs::write(dir.join("relations.md"), relations_page()).is_ok());
    assert!(fs::write(dir.join("access-rules.md"), access_rules_page()).is_ok());
    let path = root().join("docs/data-model.md");
    let page = fs::read_to_string(&path).unwrap_or_default();
    let table = id_types_doc::table_of_tree().unwrap_or_else(|problems| panic!("{problems}"));
    let spliced = id_types_doc::spliced(&page, &table);
    assert!(spliced.is_some_and(|text| fs::write(&path, text).is_ok()));
}

#[test]
fn a_part_that_is_missing_or_too_much_is_named() {
    let code = set(&["text", "tags"]);
    let found = problems(
        "control",
        &code,
        &[
            ("server module", set(&["text", "tags"])),
            ("admin module", set(&["text"])),
            ("admin gallery entry", set(&["text", "tags", "ghost"])),
            ("heading in the reference page", set(&["tags"])),
        ],
    );
    assert_eq!(
        found,
        vec![
            "control `tags` has no admin module",
            "the admin gallery entry `ghost` is not a control of the registry",
            "control `text` has no heading in the reference page",
        ]
    );
    assert!(problems("format", &code, &[("server module", code.clone())]).is_empty());
}

#[test]
fn the_ids_of_a_folder_follow_the_rule_of_the_registry_build_helper() {
    use headla_arch::registries::has_gallery;
    assert!(entry_ids("crates/core/src/presentation/controls").contains("long-text"));
    assert!(
        entry_ids("admin/src/presentation/controls").contains("rich-text"),
        "a folder is an entry"
    );
    assert!(!entry_ids("admin/src/presentation/controls").contains("mod"));
    assert!(has_gallery(
        "impl X {\n    fn gallery(&self) -> Gallery {\n"
    ));
    assert!(!has_gallery("impl X {\n    // fn gallery(&self)\n}\n"));
}

#[test]
fn every_event_of_the_catalogue_is_in_the_jobs_document_and_is_a_constant_of_the_events_crate() {
    let jobs = fs::read_to_string(root().join("docs/jobs.md")).unwrap_or_default();
    let names = [
        headla_events::names::ITEM_CREATED,
        headla_events::names::ITEM_UPDATED,
        headla_events::names::ITEM_DELETED,
        headla_events::names::USER_CREATED,
        headla_events::names::USER_UPDATED,
        headla_events::names::USER_DELETED,
    ];
    let catalogue: Vec<&str> = headla_core::event_catalogue()
        .iter()
        .map(|e| e.name)
        .collect();
    assert_eq!(catalogue, names);
    for name in catalogue {
        assert!(
            jobs.contains(&format!("`{name}`")),
            "docs/jobs.md has no `{name}`"
        );
    }
}
