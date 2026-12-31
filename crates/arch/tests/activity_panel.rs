//! An activity list has no details panel of its own (issue #512): the details of a clicked entry are drawn by one component,
//! `SelectedRow` of the shell's list panel. Every page that holds an activity list (`ActivityList`, an item's `history`) must reach it:
//! the entry becomes the shell's selected row, and the page's panel shows `SelectedRow`. Closest existing test: `page_kinds.rs` (a
//! rule over the admin's Rust files, also shown on planted text); it is about widths, so this rule cannot be added to it.

use headla_arch::source_scan::files;

const SHARED: &str = "admin/src/app/shell/aside/panels/list/view.rs";
/// What only the shared panel draws: the parts of the details of an entry.
const DRAWN_BY_SHARED: [&str; 5] = [
    "\"aside-selection\"",
    "\"aside-changes\"",
    "\"aside-summary\"",
    "Changes {",
    "ChangeRow {",
];
/// What a page that holds an activity list says.
const HOLDS_A_LIST: [&str; 3] = [
    "ActivityList {",
    "activity_api::history(",
    "activity::history(",
];

/// The code of a file: comments left out, so a word in a comment counts for nothing.
fn code(text: &str) -> String {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_test_file(path: &str) -> bool {
    path.ends_with("_tests.rs") || path.ends_with("/tests.rs")
}

/// The files that draw the details of an entry although they are not the shared panel.
fn own_panels(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(path, text)| {
            path != SHARED
                && !is_test_file(path)
                && DRAWN_BY_SHARED.iter().any(|m| code(text).contains(m))
        })
        .map(|(path, _)| path.clone())
        .collect()
}

/// The domain folder of a page (`admin/src/features/<domain>/…`).
fn domain(path: &str) -> Option<&str> {
    path.strip_prefix("admin/src/features/")?.split('/').next()
}

/// Where the panel of a domain's pages is drawn when it is not `admin/src/features/<domain>/panel.rs`.
const PANEL_OF: [(&str, &str); 1] = [("users", "admin/src/app/shell/aside/panels/user.rs")];

/// The file that draws the panel of the pages of `domain`.
fn panel_of(domain: &str) -> String {
    PANEL_OF.iter().find(|(d, _)| *d == domain).map_or_else(
        || format!("admin/src/features/{domain}/panel.rs"),
        |(_, file)| file.to_string(),
    )
}

/// The pages that hold an activity list (outside the activity feature, which draws the list itself) whose own panel, the file
/// `panel_of` names, is missing or does not show `SelectedRow`; each is told with the reason.
fn without_shared_panel(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter_map(|(path, text)| {
            let d = domain(path).filter(|d| *d != "activity")?;
            if is_test_file(path) || !HOLDS_A_LIST.iter().any(|m| code(text).contains(m)) {
                return None;
            }
            let panel = panel_of(d);
            match sources.iter().find(|(p, _)| *p == panel) {
                None => Some(format!("{path}: its panel {panel} does not exist")),
                Some((_, t)) if !code(t).contains("SelectedRow {") => Some(format!(
                    "{path}: its panel {panel} does not show SelectedRow"
                )),
                Some(_) => None,
            }
        })
        .collect()
}

/// The files outside the activity feature and the shared panel that build the details of an entry themselves.
fn builds_details(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(path, text)| {
            path != SHARED
                && domain(path) != Some("activity")
                && !is_test_file(path)
                && ["panel_pairs(", "changes_of("]
                    .iter()
                    .any(|m| code(text).contains(m))
        })
        .map(|(path, _)| path.clone())
        .collect()
}

#[test]
fn only_the_shared_panel_draws_the_details_of_an_entry() {
    let sources = files("admin/src", &["rs"]);
    assert!(sources.len() >= 300, "{} files", sources.len());
    assert!(
        code(
            &sources
                .iter()
                .find(|(p, _)| p == SHARED)
                .map(|(_, t)| t.clone())
                .unwrap_or_default()
        )
        .contains("\"aside-selection\""),
        "{SHARED} does not draw the details any more"
    );
    assert_eq!(own_panels(&sources), Vec::<String>::new());
    assert_eq!(builds_details(&sources), Vec::<String>::new());
}

#[test]
fn a_page_with_an_activity_list_shows_the_shared_panel_for_it() {
    let sources = files("admin/src", &["rs"]);
    let holders = sources
        .iter()
        .filter(|(p, t)| {
            domain(p).is_some_and(|d| d != "activity")
                && HOLDS_A_LIST.iter().any(|m| code(t).contains(m))
        })
        .count();
    assert!(
        holders >= 2,
        "the pages with an activity list were not found: {holders}"
    );
    assert_eq!(without_shared_panel(&sources), Vec::<String>::new());
}

#[test]
fn a_planted_panel_of_an_activity_list_is_named() {
    let planted = vec![(
        "admin/src/features/activity/pages/activity/own.rs".to_string(),
        "div { \"data-testid\": \"aside-selection\" }".to_string(),
    )];
    assert_eq!(own_panels(&planted).len(), 1);
    let comment = vec![(
        "admin/src/a.rs".to_string(),
        "// \"aside-changes\" is drawn elsewhere".to_string(),
    )];
    assert!(own_panels(&comment).is_empty(), "a comment is no panel");
}

#[test]
fn a_planted_page_with_a_list_and_no_shared_panel_is_named() {
    let page = "admin/src/features/jobs/pages/log.rs".to_string();
    let list = (page.clone(), "ActivityList { }".to_string());
    assert_eq!(
        without_shared_panel(std::slice::from_ref(&list)).len(),
        1,
        "no panel file"
    );
    let panel = |text: &str| {
        (
            "admin/src/features/jobs/panel.rs".to_string(),
            text.to_string(),
        )
    };
    assert_eq!(
        without_shared_panel(&[list.clone(), panel("div {}")]).len(),
        1,
        "a panel of its own"
    );
    // A `SelectedRow` elsewhere in the domain or the shell does not count: it has to be the page's panel.
    let elsewhere = (
        "admin/src/features/jobs/other.rs".to_string(),
        "SelectedRow {}".to_string(),
    );
    assert_eq!(
        without_shared_panel(&[list.clone(), panel("div {}"), elsewhere]).len(),
        1
    );
    assert!(without_shared_panel(&[list, panel("SelectedRow {}")]).is_empty());
    // The users pages are held to the person's panel of the shell.
    let users = (
        "admin/src/features/users/pages/tab.rs".to_string(),
        "ActivityList { }".to_string(),
    );
    let shell = |t: &str| (panel_of("users"), t.to_string());
    assert_eq!(without_shared_panel(&[users.clone(), shell("")]).len(), 1);
    assert!(without_shared_panel(&[users, shell("SelectedRow {}")]).is_empty());
}

#[test]
fn a_planted_builder_of_details_outside_the_activity_feature_is_named() {
    let own = vec![(
        "admin/src/features/jobs/panel.rs".to_string(),
        "panel_pairs(a)".to_string(),
    )];
    assert_eq!(builds_details(&own).len(), 1);
    let rows = vec![(
        "admin/src/features/activity/pages/activity/rows.rs".to_string(),
        "panel_pairs(a)".to_string(),
    )];
    assert!(builds_details(&rows).is_empty());
}
