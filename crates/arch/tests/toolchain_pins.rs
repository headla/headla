//! Every workflow builds with the toolchain `rust-toolchain.toml` names (issue #7 review). A workflow that types the version
//! (`toolchain: "1.100.0"`) must type that same one: rustup builds with the file's toolchain anyway, and after a bump the typed one
//! is the toolchain that got the extra targets, so cross builds fail with a missing std.
//!
//! A Linux job names its Ubuntu version too (issue #2050): `ubuntu-latest` becomes another system one day, whose packages may have
//! other names, and every check stops then.
//!
//! The closest test is `every_workflow_asks_for_the_least_it_needs` in `repository.rs`, which also reads every workflow; it
//! cannot be extended because `repository.rs` is near the size limit and that test is about permissions.

use headla_arch::source_scan::root;
use std::fs;

/// The `channel` of `rust-toolchain.toml`.
fn channel() -> String {
    let text = fs::read_to_string(root().join("rust-toolchain.toml")).unwrap_or_default();
    text.lines()
        .find_map(|l| l.strip_prefix("channel = \""))
        .map(|v| v.trim_end_matches('"').to_string())
        .unwrap_or_default()
}

/// Every `toolchain:` value typed in `text`, without quotes.
fn typed(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("toolchain:"))
        .map(|v| v.trim().trim_matches('"').to_string())
        .collect()
}

#[test]
fn every_typed_toolchain_is_the_one_rust_toolchain_toml_names() {
    let want = channel();
    assert!(!want.is_empty(), "rust-toolchain.toml has no channel");
    let dir = root().join(".github/workflows");
    let mut seen = 0;
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let text = fs::read_to_string(entry.path()).unwrap_or_default();
        for got in typed(&text) {
            seen += 1;
            assert_eq!(
                got,
                want,
                "{}: toolchain {got}, rust-toolchain.toml says {want}",
                entry.path().display()
            );
        }
    }
    assert!(
        seen > 0,
        "no workflow names a toolchain: the reader is broken"
    );
}

#[test]
fn the_reader_finds_typed_toolchains() {
    let planted = "    with:\n      toolchain: \"1.2.3\"\n      targets: x\n  toolchain-free: y\n";
    assert_eq!(typed(planted), vec!["1.2.3".to_string()]);
}

/// The lines of `text` that ask for whatever Ubuntu is the newest, comments left out.
fn newest_ubuntu(text: &str) -> Vec<&str> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or_default().trim())
        .filter(|l| l.contains("ubuntu-latest"))
        .collect()
}

#[test]
fn every_linux_job_names_its_ubuntu_version() {
    let dir = root().join(".github/workflows");
    let mut read = 0;
    for entry in fs::read_dir(&dir).unwrap().flatten() {
        let text = fs::read_to_string(entry.path()).unwrap();
        let found = newest_ubuntu(&text);
        assert!(found.is_empty(), "{}: {found:?}", entry.path().display());
        read += usize::from(text.contains("ubuntu-24.04"));
    }
    assert!(read > 2, "only {read} workflows run on Ubuntu 24.04");
    let planted =
        "  # ubuntu-latest\n  runs-on: ubuntu-24.04\n  runs-on: ${{ vars.X || 'ubuntu-latest' }}\n";
    assert_eq!(newest_ubuntu(planted).len(), 1);
}
