//! The merge gate's mutation testing on a copy of Headla itself (issue #950): a change that touches `key` in
//! `crates/wire/src/search.rs` (behind the `openapi` feature of `headla-wire`) has its mutant caught by the test
//! in that file, with no line of the equivalent list to excuse it. It is the only test that runs the gate on
//! Headla (issue #966); `merge_gate_error_value.rs` only checks what compiles there. The copy it starts from is made as
//! well in a copy of the tree without any repository around it, as cargo-mutants runs the tests in the gate's scratch copy (issue #960).
//!
//! The copy takes only the files git tracks, and the gate builds it in a folder of its own in the shared target, from a
//! copy at the same path on every run, so the next run reuses the build (issue #959). That path is held by one test run
//! at a time. The folder is its own because cargo keeps one build of `headla-wire` for a target folder: built in the
//! shared one, it named the files of this copy, so a real gate there never compiled a mutant of `headla-wire` again and
//! reported each as survived (issue #1142).
//!
//! Moved from `merge_gate_features.rs` (closest test file, with
//! `a_feature_gated_function_with_a_test_under_its_feature_has_its_mutants_caught`): that file reached the
//! 300-line limit with the check that the build is reused.

mod merge_gate_helpers;

use headla_arch::source_scan::{as_written, root};
use merge_gate_helpers::{
    commit, copy_files, gate_built_in, headla_copy, headla_copy_in, hold, product_files, read, run,
    scratch, scratch_at, shared_target, shown, tools, tracked_files, tree_files, Scratch,
};
use std::fs;
use std::path::{Path, PathBuf};

/// A line inside the body of `key` in `crates/wire/src/search.rs` (behind the `openapi` feature of
/// `headla-wire`): cargo-mutants mutates a function only when the change touches its body.
const KEY_BODY: &str = "    OneOfBuilder::new()\n";
/// The mutant #829 had to list as equivalent until the gate tested with all features.
const KEY_MUTANT: (&str, &str) = (
    "crates/wire/src/search.rs:22:",
    ": replace key -> utoipa::openapi::schema::Schema with Default::default()",
);

/// Run the test `name` of this file as cargo-mutants does in the gate's scratch copy: in the `tree`, with no
/// repository around it. It passes.
fn passes_in(name: &str, tree: &Path) {
    let manifest = tree.join("crates/arch");
    let ceiling = [
        ("GIT_CEILING_DIRECTORIES", tree.parent().unwrap_or(tree)),
        (headla_testroot::MANIFEST_DIR_VARIABLE, manifest.as_path()),
    ];
    let (code, said) = run(tree, "git", &["rev-parse"], &ceiling);
    assert_ne!(code, 0, "the copy is in a repository: {said}");
    let this = std::env::current_exe().unwrap_or_default();
    let args = ["--exact", name, "--nocapture"];
    let (code, said) = run(&manifest, &this.display().to_string(), &args, &ceiling);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("1 passed"), "{said}");
}

// Closest test: `a_copy_of_headla_holds_every_file_of_its_tree_on_a_branch_of_its_own` below. It is not
// extended: this case runs that very test, as cargo-mutants does in the gate's scratch copy (issue #960): from a
// copy of the tree without `.git`, with `GIT_CEILING_DIRECTORIES` at the copy's parent, so no repository is
// around it. It runs the copy test, not the gate test, so the gate runs once per test run (issue #966).
#[test]
fn a_copy_of_headla_is_made_from_a_copy_of_the_tree_without_git() {
    let copy = scratch("tree-without-git");
    copy_files(&root(), &copy);
    passes_in(
        "a_copy_of_headla_holds_every_file_of_its_tree_on_a_branch_of_its_own",
        &copy,
    );
}

// Closest test: `the_openapi_key_mutant_of_829_is_caught_by_the_test_in_its_file` below, which makes the same
// copy. It is not extended: that test then runs the whole gate, and the test without git above runs this one,
// so only one test of this binary runs the gate (issue #966).
#[test]
fn a_copy_of_headla_holds_every_file_of_its_tree_on_a_branch_of_its_own() {
    let dir = headla_copy("files");
    assert_eq!(tree_files(&dir), tracked_files(&root()));
    let (code, branch) = run(&dir, "git", &["branch", "--show-current"], &[]);
    assert_eq!((code, branch.trim()), (0, "change"));
    let (code, status) = run(&dir, "git", &["status", "--porcelain"], &[]);
    assert_eq!((code, status.as_str()), (0, ""), "the copy has changes");
}

// Closest test: `a_second_gate_names_the_holder_even_over_older_text_in_the_lock` in `merge_gate_scratch.rs`
// (the gate's own lock on its scratch copy). It is not extended: that lock is the gate's, taken in Python, while
// this one keeps two test runs from emptying the fixed copy folder of the test below (issue #959).
#[test]
fn a_held_copy_folder_is_not_held_twice_until_its_holder_ends() {
    let base = scratch("hold");
    let folder = base.join("copy");
    let held = hold(&folder);
    let other = fs::OpenOptions::new()
        .write(true)
        .open(folder.with_extension("lock"));
    let other = other.unwrap_or_else(|e| panic!("no lock file: {e}"));
    assert!(other.try_lock().is_err(), "the folder was held twice");
    drop(held);
    // A child process another test starts at this moment shares the open lock file until its exec closes it, so
    // the lock can look held for a few milliseconds after the drop; try again for up to 2 s (issue #1042).
    for _ in 0..20 {
        match other.try_lock() {
            Ok(()) => return,
            Err(fs::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(100))
            }
            Err(e) => panic!("cannot try the lock: {e}"),
        }
    }
    assert!(other.try_lock().is_ok(), "the folder stayed held");
}

/// The folder of the gate's scratch copy named in the cargo-mutants log `log`: it is in the target `target`.
fn gate_tree(log: &str, target: &Path) -> Option<PathBuf> {
    let start = format!("{}/merge-gate-tree-", target.display());
    let at = log.find(&format!("({start}"))? + 1;
    let rest = log.get(at..)?;
    let end = rest.get(start.len()..)?.find(['/', ')'])? + start.len();
    rest.get(..end).map(PathBuf::from)
}

/// Build the gate's scratch copy once more with the build command of the cargo-mutants log `log`, in the
/// target `target`; (exit code, what cargo said, the copy's folder).
fn build_again(log: &str, target: &Path) -> (i32, String, PathBuf) {
    let tree =
        gate_tree(log, target).unwrap_or_else(|| panic!("no scratch copy in {target:?}: {log}"));
    let command = log
        .lines()
        .filter_map(|l| l.strip_prefix("*** "))
        .find(|l| l.contains(" test --no-run "))
        .unwrap_or_else(|| panic!("no build command: {log}"));
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or("cargo");
    let args: Vec<&str> = words.collect();
    let envs = [
        ("CARGO_TARGET_DIR", target),
        ("GIT_CEILING_DIRECTORIES", target),
        // The words are read below, so without the colours of a workflow.
        ("CARGO_TERM_COLOR", Path::new("never")),
    ];
    let (code, said) = run(&tree, program, &args, &envs);
    (code, said, tree)
}

/// [`headla_copy_in`] the folder `dir`, with a commit on `change` that touches the body of `key`.
fn key_touched(dir: Scratch) -> Scratch {
    let dir = headla_copy_in(dir);
    let search = fs::read_to_string(dir.join("crates/wire/src/search.rs")).unwrap_or_default();
    assert_eq!(
        search.matches(KEY_BODY).count(),
        1,
        "`key` changed: {search}"
    );
    let touched = search.replace(
        KEY_BODY,
        &format!("{KEY_BODY}        // touched, so the gate mutates `key` (#950)\n"),
    );
    commit(
        &dir,
        &[("crates/wire/src/search.rs", &touched)],
        "chore: touch key",
    );
    dir
}

/// Build the gate's scratch copy named in the cargo-mutants log `log` once more in `target`: it succeeds and
/// compiles no dependency again, only the copy's own crates whose files cargo-mutants restored.
fn assert_reused(log: &str, target: &Path) {
    let (code, again, tree) = build_again(log, target);
    assert_eq!(code, 0, "{again}");
    let tree = format!("({}/", tree.display());
    let rebuilt: Vec<&str> = again
        .lines()
        .filter(|l| l.trim_start().starts_with("Compiling ") && !l.contains(&tree))
        .collect();
    assert!(again.contains("Fresh "), "nothing was reused: {again}");
    assert!(
        rebuilt.is_empty(),
        "dependencies were built again: {rebuilt:#?}"
    );
}

// Closest test: `a_feature_gated_function_with_a_test_under_its_feature_has_its_mutants_caught` in
// `merge_gate_features.rs`. It is not extended: it plants a one-crate repository, while this case needs Headla's
// own workspace, so the real `key` of `headla-wire` and its real test `key_is_one_of_a_whole_number_or_a_string`
// are what the gate runs.
#[test]
fn the_openapi_key_mutant_of_829_is_caught_by_the_test_in_its_file() {
    tools();
    let shared = fs::canonicalize(shared_target()).unwrap_or_else(|_| shared_target());
    let folder = shared.join("merge-gate-headla-copy");
    let target = folder.join("target");
    let _held = hold(&folder);
    let dir = key_touched(scratch_at(folder.join("repo")));
    let out = scratch_at(folder.join("out"));
    let args = [
        "mutants",
        "--base",
        "main",
        "--out",
        &out.display().to_string(),
    ];
    let (code, said) = gate_built_in(&target, &dir, &args);
    let results = out.join("mutants/mutants.out");
    let caught = fs::read_to_string(results.join("caught.txt")).unwrap_or_default();
    assert!(
        caught
            .lines()
            .any(|l| l.starts_with(KEY_MUTANT.0) && l.trim_end().ends_with(KEY_MUTANT.1)),
        "not caught: {caught}\n{said}"
    );
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains(", 0 survived (0 listed as equivalent)"),
        "{said}"
    );
    // The gate built in the folder that stays between runs, and a second build there compiles no dependency again:
    // only the copy's own crates whose files cargo-mutants restored may be built anew (issue #959).
    let log = fs::read_to_string(results.join("log/baseline.log")).unwrap_or_default();
    assert_reused(&log, &target);
    assert!(
        !dir.join("target").exists(),
        "the copy holds a build of its own"
    );
}

// Closest test: `the_openapi_key_mutant_of_829_is_caught_by_the_test_in_its_file` above, which runs the whole gate on such
// a copy. It is not extended: its change is one function of `headla-wire`, and this case builds nothing: it reads the list
// of the mutants of a registry folder, and every file of the copy as the rules of this crate read it (issue #1159).
#[test]
fn the_mutants_of_a_file_codec_are_listed_and_every_product_file_is_reached() {
    let dir = headla_copy("registries");
    let tree = shown(&dir);
    let mut registries = 0;
    for path in product_files(&dir) {
        let (source, copied) = (read(&dir, &path), read(&tree, &path));
        registries += usize::from(copied.contains("\n#[cfg(any())] #[path = "));
        assert!(as_written(&copied) == source, "{path} is not as written");
    }
    assert!(registries > 20, "{registries} registries");
    let frames = "crates/services/src/files/codecs/webp/frames.rs";
    let args = ["mutants", "--list", "--colors", "never", "--file", frames];
    let (code, listed) = run(&tree, "cargo", &args, &[]);
    assert_eq!(code, 0, "{listed}");
    let of_frames = listed.lines().filter(|l| l.starts_with(frames)).count();
    assert!(of_frames > 20, "{of_frames} mutants of {frames}: {listed}");
}

// Closest test: `a_copy_of_headla_is_made_from_a_copy_of_the_tree_without_git` above. It is not extended: its tree is as
// its author wrote it, and this one is the gate's scratch copy, whose files already hold the lines the gate writes.
#[test]
fn the_scratch_copy_is_made_from_the_scratch_copy_too() {
    let dir = headla_copy("again");
    let name = "the_mutants_of_a_file_codec_are_listed_and_every_product_file_is_reached";
    passes_in(name, &shown(&dir));
}
