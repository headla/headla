//! The list of activity actions is complete: every action a service writes with a literal name is in
//! `ACTIONS`, so the admin has a readable label for it (issue #104).

use headla_core::ACTIONS;
use std::fs;
use std::path::{Path, PathBuf};

/// Found when the test runs, not when it was built (a shared target folder may hold a build from another checkout).
fn root() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path.display().to_string();
            if !name.contains("tests") {
                out.push((name, fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
}

/// The first string literal after the first comma of a call: `Audit::new(&who, "login", …)`.
fn action_of(call: &str) -> Option<String> {
    let after = &call[call.find(',')? + 1..];
    let open = after.find('"')?;
    let rest = &after[open + 1..];
    let literal = &rest[..rest.find('"')?];
    let before_literal = &after[..open];
    (before_literal.trim().is_empty()
        && literal.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
    .then(|| literal.to_string())
}

#[test]
fn every_action_written_with_a_literal_name_is_in_the_list() {
    let mut files = vec![];
    sources(&root().join("crates/services/src"), &mut files);
    let mut seen = 0;
    for (name, text) in &files {
        for (at, _) in text.match_indices("Audit::new(") {
            if let Some(action) = action_of(&text[at..]) {
                seen += 1;
                assert!(
                    ACTIONS.contains(&action.as_str()),
                    "{name}: \"{action}\" is not in ACTIONS"
                );
            }
        }
    }
    assert!(seen > 10, "the scan found only {seen} actions");
}

#[test]
fn the_list_has_no_duplicates() {
    let mut sorted = ACTIONS.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), ACTIONS.len());
}
