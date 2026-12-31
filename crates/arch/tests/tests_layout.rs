//! Test file naming over the real tree and on planted names.

use headla_arch::naming::misnamed;
use headla_arch::source_scan::rust_sources;

fn file(path: &str) -> (String, String) {
    (path.to_string(), String::new())
}

#[test]
fn test_files_are_named_tests_rs_with_a_prefix() {
    assert_eq!(misnamed(&rust_sources()), Vec::<String>::new());
}

#[test]
fn planted_misnamed_test_files_are_found() {
    let found = misnamed(&[
        file("crates/x/src/items_tests.rs"),
        file("crates/x/src/tests.rs"),
        file("crates/x/src/tests_values.rs"),
        file("crates/x/src/test_support.rs"),
        file("crates/x/tests/anything.rs"),
        file("crates/testkit/src/lib.rs"),
        file("crates/x/src/contest.rs"),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/x/src/tests.rs",
            "crates/x/src/tests_values.rs",
            "crates/x/src/test_support.rs"
        ]
    );
}
