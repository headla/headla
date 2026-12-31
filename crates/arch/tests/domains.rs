//! Domain rules over the real tree: `crates/core/src` has only domain folders (and the shared ones) and the few
//! loose files of the crate root. Shown on planted layouts too.

use headla_arch::domains::{
    api_layout_problems, core_layout_problems, services_layout_problems, steps_layout_problems,
    DOMAINS,
};
use headla_arch::source_scan::root;
use std::fs;

fn entry(name: &str, dir: bool) -> (String, bool) {
    (name.to_string(), dir)
}

fn top_of(dir: &str) -> Vec<(String, bool)> {
    let mut entries = vec![];
    if let Ok(read) = fs::read_dir(root().join(dir)) {
        for item in read.flatten() {
            entries.push((
                item.file_name().to_string_lossy().into_owned(),
                item.path().is_dir(),
            ));
        }
    }
    entries
}

#[test]
fn core_is_grouped_by_domain() {
    let entries = top_of("crates/core/src");
    assert!(entries.len() >= 10, "{entries:?}");
    assert_eq!(core_layout_problems(&entries), Vec::<String>::new());
}

#[test]
fn services_are_grouped_by_domain() {
    let entries = top_of("crates/services/src");
    assert!(entries.len() >= 10, "{entries:?}");
    assert_eq!(services_layout_problems(&entries), Vec::<String>::new());
}

#[test]
fn the_api_is_grouped_by_domain() {
    let entries = top_of("crates/api/src");
    assert!(entries.len() >= 8, "{entries:?}");
    assert_eq!(api_layout_problems(&entries), Vec::<String>::new());
}

#[test]
fn the_self_test_steps_are_grouped_by_domain() {
    let entries = top_of("crates/check/src/steps");
    assert!(entries.len() >= 8, "{entries:?}");
    assert_eq!(steps_layout_problems(&entries), Vec::<String>::new());
}

#[test]
fn the_domain_list_is_the_one_of_the_architecture_document() {
    let text = fs::read_to_string(root().join("ARCHITECTURE.md")).unwrap_or_default();
    for domain in DOMAINS {
        assert!(text.contains(&format!("| `{domain}` |")), "{domain}");
    }
    assert_eq!(DOMAINS.len(), 17);
}

#[test]
fn a_planted_folder_or_file_outside_the_domains_is_found() {
    let found = core_layout_problems(&[
        entry("auth", true),
        entry("time", true),
        entry("lib.rs", false),
        entry("schema", true),
        entry("transport.rs", false),
        entry("misc", true),
    ]);
    assert_eq!(
        found,
        [
            "crates/core/src/misc: a folder that is not a domain",
            "crates/core/src/schema: a folder that is not a domain",
            "crates/core/src/transport.rs: a file that is not a domain",
        ]
    );
    let found = api_layout_problems(&[
        entry("auth", true),
        entry("http", true),
        entry("lib.rs", false),
        entry("controllers", true),
        entry("reply.rs", false),
    ]);
    assert_eq!(
        found,
        [
            "crates/api/src/controllers: a folder that is not a domain",
            "crates/api/src/reply.rs: a file that is not a domain",
        ]
    );
    let found = steps_layout_problems(&[
        entry("auth", true),
        entry("ui", true),
        entry("mod.rs", false),
        entry("browser", true),
        entry("cache.rs", false),
    ]);
    assert_eq!(
        found,
        [
            "crates/check/src/steps/browser: a folder that is not a domain",
            "crates/check/src/steps/cache.rs: a file that is not a domain",
        ]
    );
    let found = services_layout_problems(&[
        entry("auth", true),
        entry("shared", true),
        entry("lib.rs", false),
        entry("sessions.rs", false),
        entry("roles", true),
    ]);
    assert_eq!(
        found,
        [
            "crates/services/src/roles: a folder that is not a domain",
            "crates/services/src/sessions.rs: a file that is not a domain",
        ]
    );
}
