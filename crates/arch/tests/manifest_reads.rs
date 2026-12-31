//! The `CARGO_MANIFEST_DIR` rule over the real tree (every test finds its folder through the helper) and on
//! planted lines. Closest existing test: `a_planted_environment_read_outside_the_config_is_found` in
//! `layers.rs` covers the environment-read rule; it allows every test folder, so it cannot see a test that
//! reads the variable at build time, and this rule is separate.

use headla_arch::manifest_reads::stray_reads;
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn every_test_finds_its_folder_through_the_helper() {
    assert_eq!(stray_reads(&rust_sources()), Vec::<String>::new());
}

#[test]
fn a_build_time_or_copied_read_is_found_and_the_helper_call_is_not() {
    let found = stray_reads(&[
        file(
            "crates/db/tests/a.rs",
            "let p = PathBuf::from(env!(\"CARGO_MANIFEST_DIR\")).join(\"x\");\n",
        ),
        file(
            "crates/db/tests/b.rs",
            "let p = headla_testroot::manifest_dir(env!(\"CARGO_MANIFEST_DIR\"));\n",
        ),
        file(
            "crates/db/tests/c.rs",
            "let p = headla_testroot::manifest_dir(\n    env!(\"CARGO_MANIFEST_DIR\"),\n);\n",
        ),
        file(
            "crates/api/tests/d.rs",
            "let v = std::env::var_os(\"CARGO_MANIFEST_DIR\");\n",
        ),
        file(
            "crates/testroot/src/lib.rs",
            "std::env::var_os(\"CARGO_MANIFEST_DIR\")\n",
        ),
        file(
            "crates/server/build.rs",
            "env::var(\"CARGO_MANIFEST_DIR\")\n",
        ),
        file("crates/core/src/x.rs", "// env!(\"CARGO_MANIFEST_DIR\")\n"),
        file(
            "crates/jobs/tests/e.rs",
            "fn manifest_dir() -> PathBuf {\n    std::env::var_os(\"CARGO_MANIFEST_DIR\").map(PathBuf::from)\n}\n",
        ),
        file(
            "crates/jobs/tests/f.rs",
            "let p = from_running(std::env::var_os(\"CARGO_MANIFEST_DIR\"), \"/x\");\n",
        ),
        file(
            "crates/jobs/tests/g.rs",
            "let p = manifest_dir(env!(\"CARGO_MANIFEST_DIR\"));\n",
        ),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/db/tests/a.rs:1",
            "crates/api/tests/d.rs:1",
            "crates/jobs/tests/e.rs:2",
            "crates/jobs/tests/f.rs:1",
            "crates/jobs/tests/g.rs:1",
        ]
    );
}

// Issue #444. The closest test is `every_test_finds_its_folder_through_the_helper`; that rule accepts every call of the helper, so it
// cannot see a second copy of the root resolver built on it, and this rule is separate.
#[test]
fn the_arch_crate_finds_the_workspace_root_in_one_place() {
    let copy = format!(
        "{}{}",
        "manifest_dir(env!(\"CARGO_MANIFEST_DIR\"))", ".join(\"../..\")"
    );
    let resolvers: Vec<String> = headla_arch::source_scan::files("crates/arch", &["rs"])
        .into_iter()
        .filter(|(_, text)| text.split_whitespace().collect::<String>().contains(&copy))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(
        resolvers,
        vec!["crates/arch/src/source_scan.rs".to_string()]
    );
}
