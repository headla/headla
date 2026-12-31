//! Time rules over the real tree: the civil-date maths is in `core::time` and nowhere else. The rule is
//! shown on planted text too.

use headla_arch::source_scan::rust_sources;
use headla_arch::time::civil_maths_outside_core_time;

fn pair(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn the_civil_date_maths_is_written_once_in_core_time() {
    let found = civil_maths_outside_core_time(&rust_sources());
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_planted_copy_of_the_maths_is_found() {
    let sources = [
        pair("crates/core/src/time/civil.rs", "let z = n + 719_468;\n"),
        pair("crates/services/src/clock.rs", "let z = days + 719_468;\n"),
        pair("admin/src/x.rs", "let z = d + 719468;\n"),
        pair("admin/src/y.rs", "let n = 1;\n"),
        pair(
            "crates/arch/src/time.rs",
            "const MARKER: &str = \"719_468\";\n",
        ),
    ];
    assert_eq!(
        civil_maths_outside_core_time(&sources),
        vec!["crates/services/src/clock.rs", "admin/src/x.rs"]
    );
}
