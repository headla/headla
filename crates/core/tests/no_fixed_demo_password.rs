//! No fixed demo password anywhere in the repository (issue #102). A password that is the same on
//! every install is a default credential: OWASP ASVS 5.0.0 V6.3.2, ETSI EN 303 645 provision 5.1
//! ("unique per device or defined by the user") and CWE-1392 name it. The demo logins get random
//! passwords per install, so the old fixed ones must not come back in the README, the docs, the
//! tests, the self-test or the code. The lists of common passwords in `crates/core/data` are the
//! one place they may stay: they are what the password policy refuses.

use std::fs;
use std::path::{Path, PathBuf};

/// The old fixed demo passwords, written in pieces so this file does not contain them.
fn forbidden() -> Vec<String> {
    ["admin", "editor", "author"]
        .iter()
        .map(|who| format!("{who}{}", 1234))
        .collect()
}

/// Found when the test runs, not when it was built (a shared target folder may hold a build from another checkout).
fn root() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const TEXT: [&str; 10] = [
    "rs", "md", "toml", "yml", "yaml", "sh", "py", "html", "css", "json",
];

fn walk(dir: &Path, hits: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let words = forbidden();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            let skipped = ["target", ".git", "shots", "node_modules", "data"];
            if !skipped.contains(&name.as_str()) || (name == "data" && !is_core_data(&path)) {
                walk(&path, hits);
            }
            continue;
        }
        let text_file = path
            .extension()
            .is_some_and(|e| TEXT.iter().any(|t| e == *t));
        if !text_file {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_default();
        for word in &words {
            if text.contains(word.as_str()) {
                hits.push(format!("{} contains {word}", path.display()));
            }
        }
    }
}

/// `crates/core/data`: the lists of common passwords.
fn is_core_data(path: &Path) -> bool {
    path.ends_with("core/data")
}

#[test]
fn no_fixed_demo_password_is_left_in_the_repository() {
    let mut hits = vec![];
    for base in ["crates", "admin", "docs", ".github", "dev-services"] {
        walk(&root().join(base), &mut hits);
    }
    for file in [
        "README.md",
        "CONTRIBUTING.md",
        "ARCHITECTURE.md",
        "CHANGELOG.md",
    ] {
        let text = fs::read_to_string(root().join(file)).unwrap_or_default();
        for word in forbidden() {
            if text.contains(&word) {
                hits.push(format!("{file} contains {word}"));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "fixed demo passwords are back:\n{}",
        hits.join("\n")
    );
}

#[test]
fn the_search_itself_finds_a_fixed_password_when_there_is_one() {
    // An empty result only means something when the search can find what it looks for.
    let dir = std::env::temp_dir().join(format!("headla-no-fixed-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    fs::write(
        dir.join("notes.md"),
        format!("log in as {}", forbidden()[0]),
    )
    .unwrap_or_default();
    let mut hits = vec![];
    walk(&dir, &mut hits);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(root().join("crates/core/data").is_dir() && root().join("README.md").is_file());
}
