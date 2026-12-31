//! The language registry on planted folders: every `<tag>.ftl` is a language, other files are not, a bad name or a missing `en.ftl` is an
//! error, and the output is in tag order and the same every time.

use super::{generate, tags};
use std::fs;
use std::path::PathBuf;

fn folder(name: &str, files: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("locales-build-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    assert!(fs::create_dir_all(root.join("locales")).is_ok());
    for f in files {
        assert!(fs::write(root.join("locales").join(f), "a = A\n").is_ok());
    }
    root
}

#[test]
fn every_ftl_file_is_a_language_in_tag_order_and_other_files_are_not() {
    let root = folder(
        "order",
        &["pt-BR.ftl", "en.ftl", "de.ftl", "ar.ftl", "README.md"],
    );
    let found = tags(&root.join("locales")).unwrap_or_default();
    assert_eq!(found, ["ar", "de", "en", "pt-BR"]);
}

#[test]
fn a_name_that_is_no_tag_or_a_folder_without_english_is_an_error() {
    let bad = folder("bad", &["en.ftl", "Arabic.ftl"]);
    assert!(tags(&bad.join("locales")).is_err_and(|e| e.contains("Arabic")));
    let none = folder("none", &["ar.ftl"]);
    assert!(tags(&none.join("locales")).is_err_and(|e| e.contains("en.ftl")));
    assert!(tags(&bad.join("missing")).is_err());
}

#[test]
fn the_generated_file_includes_each_file_by_path_and_is_the_same_every_time() {
    let root = folder("source", &["en.ftl", "ar.ftl"]);
    let out = root.join("out");
    assert!(fs::create_dir_all(&out).is_ok());
    assert!(generate(&root.join("locales"), &out).is_ok());
    let first = fs::read_to_string(out.join("languages.rs")).unwrap_or_default();
    assert!(first.contains("(\"en\", include_str!(") && first.contains("(\"ar\", include_str!("));
    assert!(first.find("\"ar\"") < first.find("\"en\""));
    assert!(generate(&root.join("locales"), &out).is_ok());
    assert_eq!(
        first,
        fs::read_to_string(out.join("languages.rs")).unwrap_or_default()
    );
}
