//! Crate rules over the real manifests (the edges are in the allowed table) and
//! on planted edges.

use headla_arch::crates::{offenders, standalone_gaps};
use headla_arch::source_scan::{files, manifests, root};

fn manifest(path: &str, body: &str) -> (String, String) {
    (path.to_string(), body.to_string())
}

/// Every crate manifest and the workspace manifest, whose `[workspace.dependencies]` resolve the inherited keys.
fn all_manifests() -> Vec<(String, String)> {
    let mut all = manifests();
    let text = std::fs::read_to_string(root().join("Cargo.toml")).unwrap_or_default();
    assert!(
        text.contains("[workspace.dependencies]"),
        "the workspace manifest is read"
    );
    all.push(manifest("Cargo.toml", &text));
    all
}

#[test]
fn crates_depend_only_on_the_crates_the_table_allows() {
    assert_eq!(offenders(&all_manifests()), Vec::<String>::new());
}

#[test]
fn every_crate_of_the_workspace_is_in_the_table() {
    let unknown: Vec<String> = offenders(&all_manifests())
        .into_iter()
        .filter(|e| e.ends_with("-> ?"))
        .collect();
    assert!(
        unknown.is_empty(),
        "add the crate to the table of architecture-plan/target.md and crates.rs: {unknown:?}"
    );
}

#[test]
fn a_planted_upward_edge_is_found() {
    let core = manifest(
        "crates/core/Cargo.toml",
        "[dependencies]\nserde.workspace = true\nheadla-db.workspace = true\n",
    );
    let db = manifest(
        "crates/db/Cargo.toml",
        "[dependencies]\nheadla-core = { workspace = true, features = [\"server\"] }\nheadla-jobs.workspace = true\n",
    );
    assert_eq!(offenders(&[core, db]), vec!["core -> db", "db -> jobs"]);
}

#[test]
fn dev_and_build_sections_count_and_testkit_is_allowed_in_them() {
    let jobs = manifest(
        "crates/jobs/Cargo.toml",
        "[dependencies]\nheadla-core.workspace = true\n\n[dev-dependencies]\nheadla-testkit.workspace = true\nheadla-db.workspace = true\n\n[build-dependencies]\nheadla-api.workspace = true\n",
    );
    assert_eq!(
        offenders(&[jobs]),
        vec!["jobs -> db (dev)", "jobs -> api (build)"]
    );
}

#[test]
fn a_crate_missing_from_the_table_and_a_dependency_on_arch_are_found() {
    let new = manifest(
        "crates/widgets/Cargo.toml",
        "[dependencies]\nheadla-core.workspace = true\n",
    );
    let api = manifest(
        "crates/api/Cargo.toml",
        "[dependencies]\nheadla-arch.workspace = true\n",
    );
    assert_eq!(
        offenders(&[new, api]),
        vec!["widgets -> ?", "widgets -> core", "api -> arch"]
    );
}

#[test]
fn the_admin_may_use_core_and_nothing_of_the_server() {
    let admin = manifest(
        "admin/Cargo.toml",
        "[dependencies]\nheadla-core = { workspace = true }\nheadla-db.workspace = true\n",
    );
    assert_eq!(offenders(&[admin]), vec!["admin -> db"]);
}

#[test]
fn the_registry_build_helper_is_allowed_in_a_build_script_and_nowhere_else() {
    let core = manifest(
        "crates/core/Cargo.toml",
        "[build-dependencies]\nheadla-registry-build.workspace = true\n",
    );
    assert_eq!(offenders(&[core]), Vec::<String>::new());
    let api = manifest(
        "crates/api/Cargo.toml",
        "[dependencies]\nheadla-registry-build.workspace = true\n",
    );
    assert_eq!(offenders(&[api]), vec!["api -> registry-build"]);
}

// Closest existing test: `the_registry_build_helper_is_allowed_in_a_build_script_and_nowhere_else`
// above. It plants the build section only; `testroot` is allowed in both test sections and in the
// normal section of `check` alone, so it needs its own planted manifests (issue #440).
#[test]
fn the_test_root_helper_is_allowed_in_test_sections_and_in_check_only() {
    let api = manifest(
        "crates/api/Cargo.toml",
        "[dependencies]\nheadla-testroot.workspace = true\n\n[dev-dependencies]\nheadla-testroot.workspace = true\n",
    );
    let db = manifest(
        "crates/db/Cargo.toml",
        "[build-dependencies]\nheadla-testroot.workspace = true\n",
    );
    let check = manifest(
        "crates/check/Cargo.toml",
        "[dependencies]\nheadla-testroot.workspace = true\n",
    );
    assert_eq!(offenders(&[api, db, check]), vec!["api -> testroot"]);
}

// Closest existing test: `the_test_root_helper_is_allowed_in_test_sections_and_in_check_only` above. It
// holds the helpers allowed in test and build sections; a standalone crate (issue #285) loses exactly those
// allowances, so it needs its own planted manifest with one edge in each section.
#[test]
fn a_standalone_crate_may_not_use_any_headla_crate_in_any_section() {
    let testroot = manifest(
        "crates/testroot/Cargo.toml",
        "[dependencies]\nheadla-core.workspace = true\n\n[dev-dependencies]\nheadla-testkit.workspace = true\n\n[build-dependencies]\nheadla-registry-build.workspace = true\n",
    );
    let registry_build = manifest(
        "crates/registry-build/Cargo.toml",
        "[dev-dependencies]\nheadla-testroot.workspace = true\n",
    );
    assert_eq!(
        offenders(&[testroot, registry_build]),
        vec![
            "testroot -> core",
            "testroot -> testkit (dev)",
            "testroot -> registry-build (build)",
            "registry-build -> testroot (dev)",
        ]
    );
}

// Closest existing test: `a_planted_upward_edge_is_found` above. It plants only the `headla-x.workspace`
// spelling; the other ways a manifest can name a workspace crate (a dotted section header, a renamed package,
// a path, a key the workspace manifest renames) each need a line of their own, and a standalone crate
// (issue #285) must not reach one by them. A commented line is no dependency.
#[test]
fn every_spelling_of_a_workspace_dependency_is_an_edge() {
    let workspace = manifest(
        "Cargo.toml",
        "[workspace.dependencies]\nbase = { package = \"headla-core\", path = \"crates/core\" } # the core\nstore = { path = \"crates/db\" }\nserde = \"1\"\n# gone = { path = \"crates/mail\" }\n\n[workspace.dependencies.bus]\npath = \"crates/events\"\n",
    );
    let testroot = manifest(
        "crates/testroot/Cargo.toml",
        "[dependencies.headla-core]\nworkspace = true\n\n[dependencies]\nbase = { package = \"headla-core\", version = \"0.1.0\" }\nsecrets = { path = \"../secrets\" }\ntight = { package=\"headla-cache\" }\nslash = { path = \"../net/\" }\nspaced = { path   =   \"../jobs//\" }\n\n[target.'cfg(unix)'.dev-dependencies]\nheadla = { path = \"../server\" }\n\n[build-dependencies]\nbase.workspace = true\nstore = { workspace = true }\nbus.workspace = true\nserde.workspace = true\ngone.workspace = true\n\n[dev-dependencies.store]\nworkspace = true\n",
    );
    assert_eq!(
        offenders(&[workspace, testroot]),
        vec![
            "testroot -> core",
            "testroot -> core",
            "testroot -> secrets",
            "testroot -> cache",
            "testroot -> net",
            "testroot -> jobs",
            "testroot -> server (dev)",
            "testroot -> core (build)",
            "testroot -> db (build)",
            "testroot -> events (build)",
            "testroot -> db (dev)",
        ]
    );
}

// Closest existing test: `every_spelling_of_a_workspace_dependency_is_an_edge` above, which plants whole
// dependency lines; a commented line must give no edge at all, so it needs a manifest whose every line is a
// comment or a commented tail, and a section header with a comment still opens its section (issue #285).
#[test]
fn a_commented_dependency_line_is_not_an_edge() {
    let testroot = manifest(
        "crates/testroot/Cargo.toml",
        "[dependencies]\n# old = { path = \"../core\" }\n  #headla-db.workspace = true\nhash = { version = \"1\", features = [\"a#b\"] } # path = \"../core\"\n\n[dev-dependencies] # helpers only\nheadla-db.workspace = true # still an edge\n",
    );
    assert_eq!(offenders(&[testroot]), vec!["testroot -> db (dev)"]);
}

// Closest existing test: `every_crate_of_the_workspace_is_in_the_table` above. It reads manifests only;
// "its own docs, examples and tests" (ARCHITECTURE.md "Standalone crates") is about the files of the crate
// folder, so this rule reads those files over the real tree and on planted ones.
#[test]
fn every_standalone_crate_has_its_own_docs_examples_and_tests() {
    let mut tree = files("crates/registry-build", &["rs", "md"]);
    tree.extend(files("crates/testroot", &["rs", "md"]));
    assert_eq!(standalone_gaps(&tree), Vec::<String>::new());
    let planted = vec![
        manifest("crates/testroot/README.md", "# headla-testroot\n"),
        manifest("crates/testroot/src/lib.rs", "#[test]\nfn a() {}\n"),
        manifest("crates/registry-build/examples/list.rs", "fn main() {}\n"),
        manifest("crates/registry-build/src/lib.rs", "pub fn run() {}\n"),
    ];
    assert_eq!(
        standalone_gaps(&planted),
        vec![
            "registry-build: no README.md",
            "registry-build: no test",
            "testroot: no example in examples/",
        ]
    );
}
