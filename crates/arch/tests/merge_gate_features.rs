//! The merge gate's mutation testing (`.github/scripts/merge_gate.py`) builds and tests every crate with all
//! its features (issue #950): a function behind an optional feature, checked by a test under the same feature,
//! has its mutants caught, not reported as survivors that no test round could fix. Before #950 cargo-mutants
//! built each crate with its default features only, so neither the code nor its test was compiled in the run
//! (seen in #829 with the `openapi` feature of `headla-wire`). The gate run on a copy of Headla itself is in
//! `merge_gate_on_headla.rs`; the tests here list and copy the files of a tree as that copy and the gate's own
//! copy step take them (issues #959, #960, #966).
//!
//! Closest test: `a_test_that_checks_the_answer_catches_every_mutant_and_passes_the_gate` in
//! `merge_gate_planted.rs` (a planted crate whose test checks the answer). It cannot be extended: that file is
//! at the 300-line limit, and this case needs its own manifest with an optional feature.

mod merge_gate_helpers;

use headla_arch::source_scan::root;
use merge_gate_helpers::{
    commit, copy_files, copy_tracked, gate_in, planted, run, scratch, tools, tracked_files, tree,
    tree_files, write,
};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

/// The planted manifest with an optional feature `twice` that no default enables.
const MANIFEST: &str = "[package]\nname = \"planted\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
[features]\ntwice = []\n";
const DOUBLE: &str = "//! planted\n/// Twice n.\n#[cfg(feature = \"twice\")]\npub fn double(n: i32) -> i32 {\n    n * 2\n}\n";
const CHECKS: &str =
    "#![cfg(feature = \"twice\")]\n#[test]\nfn doubles() {\n    assert_eq!(planted::double(3), 6);\n}\n";

#[test]
fn a_feature_gated_function_with_a_test_under_its_feature_has_its_mutants_caught() {
    tools();
    let start = [("Cargo.toml", MANIFEST), ("src/lib.rs", "//! planted\n")];
    let dir = planted("feature-gated", &start);
    commit(
        &dir,
        &[("src/lib.rs", DOUBLE), ("tests/double.rs", CHECKS)],
        "feat: double",
    );
    let (code, said) = gate_in(&dir, "mutants", "main");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(", 0 survived"), "{said}");
    assert!(!said.contains(" 0 caught"), "no mutant was caught: {said}");
    assert!(
        said.contains("**passed** Mutation testing") && said.contains("MERGE_GATE_OK"),
        "{said}"
    );
}

/// Files Headla's `.gitignore` names, which the gate's copy step leaves out too (issue #966).
const IGNORED: [(&str, &str); 7] = [
    (".env", "SECRET=x\n"),
    ("shots/review-1/a.png", "x"),
    ("docs/a.png", "x"),
    ("self-test.json", "{}"),
    ("MECHANICS.md", "x"),
    ("mechanics.json", "{}"),
    ("headla-files/u/a.txt", "x"),
];

// Closest test: `headla_copy` as used by `the_openapi_key_mutant_of_829_is_caught_by_the_test_in_its_file`
// in `merge_gate_on_headla.rs` (issue #960). It is not extended: that test lists a git checkout, and the gate's scratch copy, where
// the listing failed, has no repository at all, which this case plants on its own.
#[test]
fn the_files_of_a_folder_without_git_are_listed_without_build_and_gate_output() {
    let dir = scratch("not-a-repo");
    assert_ne!(
        run(&dir, "git", &["rev-parse"], &[]).0,
        0,
        "{} is in a repository",
        dir.display()
    );
    let ignore = fs::read_to_string(root().join(".gitignore")).unwrap_or_default();
    let kept = [
        ("Cargo.toml", "[workspace]\n"),
        ("src/lib.rs", "//! a\n"),
        ("docs/a b.md", "b\n"),
        // Headla's own rules, which the gate's copy step follows too (issue #966).
        (".gitignore", ignore.as_str()),
        ("crates/mail/src/brand/headla-mark.png", "png"),
    ];
    let left_out = [
        ("target/debug/build.bin", "x"),
        ("crates/a/target/x", "x"),
        ("mutants.out/caught.txt", "x"),
        ("mutants.out.old/missed.txt", "x"),
        ("src/__pycache__/m.pyc", "x"),
        (".git/HEAD", "ref: refs/heads/main\n"),
    ];
    write(&dir, &[&kept[..], &left_out[..], &IGNORED[..]].concat());
    let links = [("lib-link.rs", "src/lib.rs"), ("docs-link", "docs")];
    for (link, to) in links {
        assert!(symlink(to, dir.join(link)).is_ok());
    }
    let listed = [
        ".gitignore",
        "Cargo.toml",
        "crates/mail/src/brand/headla-mark.png",
        "docs-link",
    ];
    let listed = [&listed[..], &["docs/a b.md", "lib-link.rs", "src/lib.rs"]].concat();
    assert_eq!(tree_files(&dir), listed);
    // Links to a file or a folder stay links, as in the gate's copy step (issue #966).
    let copy = scratch("not-a-repo-copy");
    copy_files(&dir, &copy);
    for (link, to) in links {
        assert_eq!(fs::read_link(copy.join(link)).ok(), Some(PathBuf::from(to)));
    }
}

// Closest test: `the_files_of_a_folder_without_git_are_listed_without_build_and_gate_output` above. It is not
// extended: that folder is in no repository, while here it is a repository whose listing fails (issue #966).
#[test]
fn a_repository_whose_listing_fails_stops_the_test_instead_of_being_walked() {
    let dir = planted("broken-index", &[("src/lib.rs", "//! a\n")]);
    write(&dir, &[(".git/index", "not an index")]);
    let listed = std::panic::catch_unwind(|| tree_files(&dir));
    assert!(listed.is_err(), "the failed listing was walked: {listed:?}");
}

// Closest test: `a_gate_killed_while_a_mutant_runs_leaves_the_tree_unchanged_and_never_blocks_the_next_run` in
// `merge_gate_planted.rs` (compares two trees). It is not extended: that file is near the 300-line limit, and its
// tree must not lose a file, while this case deletes a tracked one (issue #966).
#[test]
fn a_deleted_tracked_file_stays_in_the_tree_without_bytes() {
    let dir = planted("deleted", &[("src/lib.rs", "//! a\n")]);
    let file = |bytes: Option<&[u8]>| ("src/lib.rs".to_string(), bytes.map(<[u8]>::to_vec));
    assert!(tree(&dir).contains(&file(Some(b"//! a\n"))));
    assert!(fs::remove_file(dir.join("src/lib.rs")).is_ok());
    let after = tree(&dir);
    assert!(after.contains(&file(None)), "{after:?}");
}

// Closest test: `a_copy_of_headla_holds_every_file_of_its_tree_on_a_branch_of_its_own` in
// `merge_gate_on_headla.rs`. It is not
// extended: it copies Headla's own checkout, where a test must not plant files other tests read, while this case
// plants a file git does not track (issue #959).
#[test]
fn a_copy_of_a_repository_takes_its_tracked_files_only() {
    let start = [("src/lib.rs", "//! a\n"), ("src/gone.rs", "//! g\n")];
    let dir = planted("tracked", &start);
    write(
        &dir,
        &[(".env.local", "SECRET=x\n"), ("notes.txt", "local\n")],
    );
    write(&dir, &[("src/staged.rs", "//! s\n")]);
    assert_eq!(run(&dir, "git", &["add", "src/staged.rs"], &[]).0, 0);
    assert!(fs::remove_file(dir.join("src/gone.rs")).is_ok());
    let copy = scratch("tracked-copy");
    copy_tracked(&dir, &copy);
    let kept = [".gitignore", "Cargo.toml", "rust-toolchain.toml"];
    let kept = [&kept[..], &["src/lib.rs", "src/staged.rs"]].concat();
    assert_eq!(tracked_files(&dir), kept);
    assert_eq!(tree_files(&copy), kept);
}
