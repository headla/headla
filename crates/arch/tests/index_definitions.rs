//! The `pg_get_indexdef` rule over the real tree (issue #1263), and on planted text.

use headla_arch::index_definitions::unguarded_calls;
use headla_arch::source_scan::rust_sources;

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn every_index_definition_is_asked_for_inside_a_case() {
    assert_eq!(unguarded_calls(&rust_sources()), Vec::<String>::new());
}

/// Closest test: `a_planted_hook_call_in_a_handler_is_found_and_the_self_test_and_tests_pass` in `limiter_calls.rs`, which plants text for a
/// rule that reads every file; this rule reads the SQL of one item, so it gets planted constants of its own. A call beside other
/// conditions is found; a call in the `THEN` of a `CASE`, in a comment and in test code is not; a `CASE` that has ended does not guard;
/// a second call on a line is checked too, a call in a `WHEN` condition of a `CASE` is not guarded, and neither is a call in a later `WHEN` after a `THEN` or in the `ELSE`
/// (each of them resets the guard of the `CASE`).
#[test]
fn a_planted_unguarded_call_is_found_and_a_guarded_one_is_accepted() {
    let text = "const GUARDED: &str = \"SELECT 1 FROM pg_class i WHERE CASE WHEN i.relname LIKE 'a%' \\\n    THEN position('x' IN pg_get_indexdef(i.oid)) > 0 ELSE false END\";\n\
const BARE: &str = \"SELECT 1 FROM pg_class i WHERE i.relname LIKE 'a%' \\\n    AND position('x' IN pg_get_indexdef(i.oid)) > 0\";\n\
// pg_get_indexdef(i.oid) is named in a comment\n\
const AFTER: &str = \"SELECT CASE WHEN true THEN 1 ELSE 2 END, pg_get_indexdef(i.oid) FROM pg_class i\";\n\
const SECOND: &str = \"SELECT CASE WHEN true THEN pg_get_indexdef(a) END AND pg_get_indexdef(b)\";\n\
const IN_WHEN: &str = \"SELECT CASE WHEN i.relname LIKE 'a%' AND pg_get_indexdef(i.oid) IS NOT NULL THEN 1 END\";\n\
const IN_SECOND_WHEN: &str = \"SELECT CASE WHEN a THEN 1 WHEN pg_get_indexdef(i.oid) IS NOT NULL THEN 2 END\";\n\
const IN_ELSE: &str = \"SELECT CASE WHEN a THEN 1 ELSE pg_get_indexdef(i.oid) END\";\n\
#[cfg(test)]\nmod tests {\n    const T: &str = \"SELECT pg_get_indexdef(i.oid)\";\n}\n";
    let sources = [pair("crates/db/src/planted.rs", text)];
    assert_eq!(
        unguarded_calls(&sources),
        vec![
            "crates/db/src/planted.rs:4",
            "crates/db/src/planted.rs:6",
            "crates/db/src/planted.rs:7",
            "crates/db/src/planted.rs:8",
            "crates/db/src/planted.rs:9",
            "crates/db/src/planted.rs:10"
        ]
    );
}
