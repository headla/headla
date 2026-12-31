//! The pages of the sidebar and of the Settings hub are one file each in `admin/src/app/shell/nav`, and no list of them is written by
//! hand. Closest existing test: `routes.rs` (a feature is one line of the router, checked by a planted case too); a page is a file, as a
//! feature is a folder, so the check has the same shape: the real tree passes, and a planted page without its entry is named.

use headla_arch::source_scan::{admin_sources, files, root, with};

const FOLDER: &str = "admin/src/app/shell/nav/";

/// The problems of the sources: an entry written outside the folder, a file of the folder without its `ENTRY`, and a file of the old list.
fn problems(sources: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for path in with(sources, "NavEntry {") {
        if !path.starts_with(FOLDER) {
            found.push(format!("{path}: an entry written outside {FOLDER}"));
        }
    }
    for (path, text) in sources.iter().filter(|(p, _)| p.starts_with(FOLDER)) {
        let file = path.rsplit('/').next().unwrap_or(path);
        if file == "mod.rs" || file.ends_with("_tests.rs") {
            continue;
        }
        if text
            .matches("pub static ENTRY: NavEntry = NavEntry {")
            .count()
            != 1
        {
            found.push(format!(
                "{path}: a page without one `pub static ENTRY: NavEntry`"
            ));
        }
    }
    if sources
        .iter()
        .any(|(p, _)| p == "admin/src/app/shell/nav.rs")
    {
        found.push("admin/src/app/shell/nav.rs: the list of pages is back in one file".into());
    }
    found
}

#[test]
fn every_page_is_a_file_of_the_nav_folder_and_no_list_is_written_by_hand() {
    assert!(!root().join("admin/src/app/shell/nav.rs").exists());
    let pages = files(FOLDER.trim_end_matches('/'), &["rs"]);
    assert!(pages.len() >= 11, "{pages:?}");
    let found = problems(&admin_sources());
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn a_planted_page_without_its_entry_and_a_planted_list_are_found() {
    let sources = vec![
        (
            format!("{FOLDER}users.rs"),
            "pub static ENTRY: NavEntry = NavEntry {".to_string(),
        ),
        (format!("{FOLDER}jobs.rs"), "pub fn helper() {}".to_string()),
        (
            "admin/src/app/shell/hub.rs".to_string(),
            "const X: NavEntry = NavEntry { testid: \"nav-x\" };".to_string(),
        ),
        ("admin/src/app/shell/nav.rs".to_string(), String::new()),
    ];
    assert_eq!(
        problems(&sources),
        vec![
            "admin/src/app/shell/hub.rs: an entry written outside admin/src/app/shell/nav/"
                .to_string(),
            "admin/src/app/shell/nav/jobs.rs: a page without one `pub static ENTRY: NavEntry`"
                .to_string(),
            "admin/src/app/shell/nav.rs: the list of pages is back in one file".to_string(),
        ]
    );
}
