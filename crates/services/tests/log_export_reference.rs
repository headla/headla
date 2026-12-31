//! The reference page of the log export sinks is what the sink registry says (issue #189): each sink describes itself and names the
//! variables it reads, and `docs/reference/log-export.md` is written from that, so a new sink is documented by its own module. After
//! adding or changing a sink run `cargo test -p headla-services --test log_export_reference -- --ignored bless`.

use headla_services::activity::export::{reference_page, sinks};
use std::fs;
use std::path::PathBuf;

fn page_path() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/reference/log-export.md")
}

#[test]
fn the_reference_page_is_what_the_sinks_say() {
    let written = fs::read_to_string(page_path()).unwrap_or_default();
    assert!(
        written == reference_page(&sinks::builtin()),
        "docs/reference/log-export.md is out of date: run cargo test -p headla-services --test log_export_reference -- --ignored bless"
    );
}

#[test]
fn the_page_has_a_heading_and_a_row_for_every_sink_and_variable() {
    let page = reference_page(&sinks::builtin());
    for kind in sinks::builtin().all() {
        assert!(
            page.contains(&format!("## {}\n", kind.id())),
            "{}",
            kind.id()
        );
        for o in kind.options() {
            assert!(page.contains(&format!("| `{}` |", o.key)), "{}", o.key);
        }
    }
}

#[test]
#[ignore = "writes docs/reference/log-export.md"]
fn bless() {
    fs::write(page_path(), reference_page(&sinks::builtin())).unwrap_or_else(|e| panic!("{e}"));
}
