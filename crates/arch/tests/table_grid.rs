//! The column template of the shared data table is written in one place (issue #1212). Closest existing test:
//! `no_page_of_a_feature_sets_a_width_of_its_own` in `page_kinds.rs`; it reads the pages of the features and lists no file that may
//! write a width, so it cannot hold a rule about the one file of a component that may.

use headla_arch::source_scan::files;
use headla_arch::table_grid::{template_writers, TABLE};

#[test]
fn table_template_once() {
    let sources = files(TABLE, &["rs"]);
    assert!(sources.len() >= 30, "{} files", sources.len());
    let mut writers: Vec<String> = template_writers(&sources)
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    writers.dedup();
    assert_eq!(writers, [format!("{TABLE}grid.rs")]);
}

#[test]
fn a_planted_second_template_is_named_and_a_comment_or_a_test_is_not() {
    let found = |path: &str, text: &str| template_writers(&[(path.to_string(), text.to_string())]);
    let row = format!("{TABLE}row.rs");
    for text in [
        "fn f() {}\nlet s = format!(\"--dt-cols:{t}\");",
        "fn f() {}\nlet s = format!(\"--dt-min:{w}px\");",
    ] {
        assert_eq!(found(&row, text), [(row.clone(), 2)], "{text}");
    }
    assert!(found(&row, "// writes \"--dt-cols\"\nlet s = \"--dt-lines:3\";").is_empty());
    let own = "let s = \"--dt-cols:1fr\";";
    assert!(found(&format!("{TABLE}row_tests.rs"), own).is_empty());
    assert!(found("admin/src/features/a/b.rs", own).is_empty());
}
