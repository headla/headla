//! Every write path fills in the presets of a grant (issue #1172), over the real tree and on planted text. The closest test is `net.rs`,
//! which holds another word to another crate.

use headla_arch::item_writes::column_checks_outside_access;
use headla_arch::source_scan::rust_sources;

#[test]
fn only_the_access_crate_calls_the_column_check() {
    let sources = rust_sources();
    assert_eq!(column_checks_outside_access(&sources), Vec::<String>::new());
    let entry = "pub fn checked_write(";
    let has_entry = |(path, text): &(String, String)| {
        path == "crates/access/src/presets.rs"
            && text.contains(entry)
            && text.contains("check_write_columns(")
    };
    assert!(sources.iter().any(has_entry), "the scan reads the check");
}

#[test]
fn a_planted_call_of_the_column_check_is_found() {
    let call = "\n    check_write_columns(&a, &c, caller, privilege, obj)?;\n";
    let sources = [
        "crates/access/src/presets.rs",
        "crates/services/src/items/write/mod.rs",
        "crates/arch/src/item_writes.rs",
    ]
    .map(|path| (path.to_string(), call.to_string()));
    assert_eq!(
        column_checks_outside_access(&sources),
        ["crates/services/src/items/write/mod.rs:2"]
    );
}
