//! Tests of the plain module list on a planted folder (issue #297): every file is a private module whose public items are
//! named one level up, helpers and tests are not modules, and an empty folder is an error.
//!
//! Closest existing test: `files_and_folders_are_entries_and_mod_rs_and_tests_are_not` in `generate_tests.rs`. It reads the
//! file of `generate`, whose entries must each have an `ENTRY` and are listed by `entries()`; these modules have neither, so
//! its assertions on `entries()` would fail here.

use super::generate_modules;
use std::fs;

#[test]
fn every_file_is_a_module_whose_items_are_named_one_level_up() {
    let root = std::env::temp_dir().join(format!("registry-modules-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for f in [
        "src/vars/mod.rs",
        "src/vars/b.rs",
        "src/vars/a.rs",
        "src/vars/a_tests.rs",
        "out/.keep",
    ] {
        assert!(fs::create_dir_all(root.join(f).parent().unwrap_or(&root)).is_ok());
        assert!(fs::write(root.join(f), "").is_ok());
    }
    assert!(generate_modules(&root, &root.join("out"), "vars", "src/vars").is_ok());
    let text = fs::read_to_string(root.join("out/vars.rs")).unwrap_or_default();
    let code: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with("//") && !l.starts_with("#[path"))
        .collect();
    assert_eq!(
        code,
        ["mod a;", "pub use a::*;", "mod b;", "pub use b::*;"],
        "{text}"
    );
    assert!(text.contains("src/vars/a.rs\"]\nmod a;"), "{text}");
    for f in ["a.rs", "b.rs"] {
        assert!(fs::remove_file(root.join("src/vars").join(f)).is_ok());
    }
    let empty = generate_modules(&root, &root.join("out"), "vars", "src/vars");
    assert!(empty.is_err_and(|e| e.contains("no entries")));
    let _ = fs::remove_dir_all(&root);
}
