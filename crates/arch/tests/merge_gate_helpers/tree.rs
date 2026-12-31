//! The files of a tree as the merge gate's copy step takes them (`merge_gate_scratch.py` `copy_tree`): git's
//! listing (tracked files and new ones `.gitignore` does not name), links kept as links, and a copy of them;
//! and a copy of the tracked files only, as a test that copies Headla's own checkout makes (issue #959).

use super::{run, scratch};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Folders the listing of a tree without git leaves out wherever they are, even with no `.gitignore` naming
/// them: git itself, builds, cargo-mutants output and Python caches. None is in the gate's scratch copy.
const NOT_LISTED: [&str; 5] = [
    ".git",
    "target",
    "mutants.out",
    "mutants.out.old",
    "__pycache__",
];

/// What git lists: tracked files (deleted ones too) and new ones no ignore rule names, NUL-separated.
const LISTING: [&str; 5] = [
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
];

/// Whether `dir` is in a git repository. Only git's own "not a git repository" answer means no: any other
/// failure (dubious ownership, a broken repository) stops the test (issue #966).
fn in_repository(dir: &Path) -> bool {
    let english = [("LC_ALL", Path::new("C"))];
    let (code, said) = run(dir, "git", &["rev-parse", "--git-dir"], &english);
    assert!(
        code == 0 || said.contains("not a git repository"),
        "git cannot tell whether {} is in a repository: {said}",
        dir.display()
    );
    code == 0
}

/// Every path git lists in `dir`, sorted, with deleted tracked files. Where `dir` is in no repository (the
/// gate's scratch copy, issue #960), git lists it through an empty repository of its own, so the same
/// `.gitignore` rules apply (issue #966), and the [`NOT_LISTED`] folders are left out.
pub fn listed_files(dir: &Path) -> Vec<String> {
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let mut files: Vec<String> = if in_repository(dir) {
        split(&expect_listed(run(dir, "git", &LISTING, &[]), dir))
    } else {
        let empty = scratch(&format!("index-{}", RUNS.fetch_add(1, Ordering::Relaxed)));
        assert_eq!(run(&empty, "git", &["init", "-q"], &[]).0, 0);
        let git = empty.join(".git");
        let envs = [("GIT_DIR", git.as_path()), ("GIT_WORK_TREE", dir)];
        let listed = expect_listed(run(dir, "git", &LISTING, &envs), dir);
        let kept = |p: &String| !p.split('/').any(|part| NOT_LISTED.contains(&part));
        split(&listed).into_iter().filter(kept).collect()
    };
    files.sort();
    files
}

/// What a listing run printed; it stops the test when git failed.
fn expect_listed((code, listed): (i32, String), dir: &Path) -> String {
    assert_eq!(
        code,
        0,
        "git cannot list the files of {}: {listed}",
        dir.display()
    );
    listed
}

/// The paths of a NUL-separated listing.
fn split(listed: &str) -> Vec<String> {
    listed
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect()
}

/// The files of the tree `dir` as paths relative to it, sorted: the [`listed_files`] that are there, files or
/// links (to a file or a folder), as the gate's copy step takes them (issue #966).
pub fn tree_files(dir: &Path) -> Vec<String> {
    listed_files(dir)
        .into_iter()
        .filter(|p| present(dir, p))
        .collect()
}

/// Every listed file of `dir` with its bytes; a deleted tracked file has none, so comparing two trees shows
/// the deletion (issue #966).
pub fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    let read = |p: String| {
        let bytes = fs::read(dir.join(&p)).ok();
        (p, bytes)
    };
    listed_files(dir).into_iter().map(read).collect()
}

/// The files of the tree `dir` that git tracks (staged new ones too), sorted, when `dir` is in a repository;
/// where it is in none (the gate's scratch copy), its [`tree_files`] (issue #959).
pub fn tracked_files(dir: &Path) -> Vec<String> {
    if !in_repository(dir) {
        return tree_files(dir);
    }
    let listed = expect_listed(run(dir, "git", &["ls-files", "-z", "--cached"], &[]), dir);
    let mut files: Vec<String> = split(&listed)
        .into_iter()
        .filter(|p| present(dir, p))
        .collect();
    files.sort();
    files
}

/// The text of the file `path` of the tree `dir`.
pub fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The Rust files of the tree `dir` in a `src` folder, the ones the gate may show cargo-mutants with another text.
pub fn product_files(dir: &Path) -> Vec<String> {
    let mut files = tracked_files(dir);
    files.retain(|p| p.ends_with(".rs") && p.contains("/src/"));
    files
}

/// Whether `path` of `dir` is there as a file or a link (to a file or a folder), not as a folder.
fn present(dir: &Path, path: &str) -> bool {
    fs::symlink_metadata(dir.join(path)).is_ok_and(|m| !m.is_dir())
}

/// Copy the [`tracked_files`] of `from` into `to`: local files git does not track (scratch notes, env files)
/// stay out of the copy (issue #959).
pub fn copy_tracked(from: &Path, to: &Path) {
    copy_listed(from, to, tracked_files(from));
}

/// Copy the files of the tree `from` (see [`tree_files`]) into `to`; a link is copied as a link.
pub fn copy_files(from: &Path, to: &Path) {
    copy_listed(from, to, tree_files(from));
}

/// Copy `paths` of `from` into `to`; a link is copied as a link.
fn copy_listed(from: &Path, to: &Path, paths: Vec<String>) {
    for path in paths {
        let (source, copy) = (from.join(&path), to.join(&path));
        assert!(copy.parent().is_some_and(|p| fs::create_dir_all(p).is_ok()));
        let copied = match fs::read_link(&source) {
            Ok(target) => std::os::unix::fs::symlink(target, &copy).is_ok(),
            Err(_) => fs::copy(&source, &copy).is_ok(),
        };
        assert!(copied, "{path} was not copied");
    }
}
