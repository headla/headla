//! No browser-built-in select, date, time, checkbox, radio, slider, number or colour control is
//! left in the admin (issue #103): every one comes from the shared components of
//! `admin/src/components`, so they look the same in every browser and follow the same keyboard
//! patterns (WAI-ARIA Authoring Practices). The search reads the source of the admin.

use std::fs;
use std::path::{Path, PathBuf};

/// What no source file of the admin may contain: a `select` element and the input types the
/// shared components replace.
const FORBIDDEN: [&str; 8] = [
    "r#type: \"date\"",
    "r#type: \"datetime-local\"",
    "r#type: \"time\"",
    "r#type: \"checkbox\"",
    "r#type: \"radio\"",
    "r#type: \"range\"",
    "r#type: \"number\"",
    "r#type: \"color\"",
];

/// Found when the test runs, not when it was built (a shared target folder may hold a build from another checkout).
fn root() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Does the text open a `select { … }` element (not `Select {`, a word ending in select, or text)?
fn has_select_element(text: &str) -> bool {
    text.match_indices("select {").any(|(at, _)| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace() || c == '{' || c == '(')
    })
}

fn walk(dir: &Path, hits: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, hits);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).unwrap_or_default();
            for word in FORBIDDEN {
                if text.contains(word) {
                    hits.push(format!("{} has {word}", path.display()));
                }
            }
            if has_select_element(&text) {
                hits.push(format!("{} has a select element", path.display()));
            }
        }
    }
}

#[test]
fn no_built_in_form_control_is_left_in_the_admin() {
    let mut hits = vec![];
    walk(&root().join("admin/src"), &mut hits);
    assert!(
        hits.is_empty(),
        "use the shared components instead:\n{}",
        hits.join("\n")
    );
}

#[test]
fn the_search_finds_a_select_element_and_ignores_the_look_alikes() {
    assert!(has_select_element("rsx! { select { class: \"x\" } }"));
    assert!(has_select_element("    select {\n"));
    assert!(!has_select_element("rsx! { Select { value } }"));
    assert!(!has_select_element("multi_select {"));
    assert!(root().join("admin/src/components/inputs/select").is_dir());
}
