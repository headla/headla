//! No test connects to a schema of a fixed name that it never drops (issue #1265), over the real tree. The planted texts are in
//! `src/schema_names/planted_tests.rs`. Closest test: `late_writes.rs`, which reads the real tree too, but for another rule.

use headla_arch::schema_names::fixed_schema_names;
use headla_arch::source_scan::rust_sources;

#[test]
fn a_test_that_names_a_schema_drops_it() {
    let found = fixed_schema_names(&rust_sources());
    assert!(
        found.is_empty(),
        "use a throwaway name (format! with the process id) and `drop_schema` at the end, and bind the name in the test \
         or as a constant of its file, or the rule cannot follow it: {found:#?}"
    );
}
