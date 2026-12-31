//! Registry rules: an entry of a registry (a control, a format) is complete. Its id is in the registry
//! of the code, it has a module on the server and one in the admin, a heading in the generated reference
//! page, and a gallery entry in its admin module. Removing any one of these makes the test fail and name
//! the part. The ids of the code are given by the caller (the test reads them from `headla-core`).

use crate::source_scan::root;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The ids of the entries in a registry folder: `long_text.rs` and `long_text/mod.rs` are `long-text`.
/// `mod.rs` and `*_tests.rs` are not entries (the same rule as `headla-registry-build`).
pub fn entry_ids(dir: &str) -> BTreeSet<String> {
    entries(&root().join(dir))
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

/// The ids of a registry folder with the text of the module of each (the file, or `mod.rs`).
pub fn entries(dir: &Path) -> Vec<(String, String)> {
    let Ok(read) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut out = vec![];
    for item in read.flatten() {
        let path = item.path();
        let file = item.file_name().to_string_lossy().into_owned();
        let (name, source) = if path.is_dir() {
            (file.clone(), fs::read_to_string(path.join("mod.rs")))
        } else {
            match file.strip_suffix(".rs") {
                Some(n) if n != "mod" && !n.ends_with("_tests") => {
                    (n.to_string(), fs::read_to_string(&path))
                }
                _ => continue,
            }
        };
        if let Ok(text) = source {
            out.push((name.replace('_', "-"), text));
        }
    }
    out.sort();
    out
}

/// The ids of the modules in `dir` that have a gallery entry (`fn gallery(`).
pub fn with_gallery(dir: &str) -> BTreeSet<String> {
    entries(&root().join(dir))
        .into_iter()
        .filter(|(_, text)| has_gallery(text))
        .map(|(id, _)| id)
        .collect()
}

/// Does a module of the admin define its gallery entry?
pub fn has_gallery(text: &str) -> bool {
    text.lines()
        .any(|l| l.trim_start().starts_with("fn gallery(&self)"))
}

/// The headings (`## id`) of a generated reference page.
pub fn headings(page: &str) -> BTreeSet<String> {
    headings_at(page, "## ")
}

/// The headings of a generated page that start with `prefix` (`### ` for the third level).
pub fn headings_at(page: &str, prefix: &str) -> BTreeSet<String> {
    fs::read_to_string(root().join(page))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.strip_prefix(prefix))
        .map(|h| h.trim().trim_matches('`').to_string())
        .collect()
}

/// The headings that start with `prefix` inside one section of a page: the lines after `section` (a heading line) up to the next
/// heading of the same level (a page can list two families under headings of the same depth).
pub fn headings_under(page: &str, section: &str, prefix: &str) -> BTreeSet<String> {
    let level = section.chars().take_while(|c| *c == '#').count();
    let text = fs::read_to_string(root().join(page)).unwrap_or_default();
    let mut inside = false;
    let mut found = BTreeSet::new();
    for line in text.lines() {
        let depth = line.chars().take_while(|c| *c == '#').count();
        if depth > 0 && depth <= level && line.chars().nth(depth) == Some(' ') {
            inside = line.trim() == section;
        } else if let (true, Some(h)) = (inside, line.strip_prefix(prefix)) {
            found.insert(h.trim().trim_matches('`').to_string());
        }
    }
    found
}

/// What is missing or too much: every id of `code` that a part does not have, and every id a part has
/// that is not in `code`. Each line names the family, the id and the part.
pub fn problems(
    family: &str,
    code: &BTreeSet<String>,
    parts: &[(&str, BTreeSet<String>)],
) -> Vec<String> {
    let mut out = vec![];
    for (part, ids) in parts {
        for id in code.difference(ids) {
            out.push(format!("{family} `{id}` has no {part}"));
        }
        for id in ids.difference(code) {
            out.push(format!(
                "the {part} `{id}` is not a {family} of the registry"
            ));
        }
    }
    out
}
