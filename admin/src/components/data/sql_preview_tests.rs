//! The text of the SQL preview.

use super::script;

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn each_statement_ends_with_a_semicolon_and_a_blank_line_separates_them() {
    assert_eq!(
        script(&list(&[
            "CREATE TABLE \"a\" (id bigint)",
            "ALTER TABLE \"a\" ENABLE ROW LEVEL SECURITY"
        ])),
        "CREATE TABLE \"a\" (id bigint);\n\nALTER TABLE \"a\" ENABLE ROW LEVEL SECURITY;"
    );
}

#[test]
fn nothing_to_run_is_an_empty_script() {
    assert_eq!(script(&[]), "");
}
