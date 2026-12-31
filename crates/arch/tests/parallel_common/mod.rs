//! Helpers shared by the tests of parallel branches (issues #295 and #297): a temporary repository with parts of this tree,
//! branches that add files, and `git` itself.

use headla_arch::source_scan::root;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs `git <args>` in `dir` with a fixed author: whether it succeeded, and what it wrote (stdout, then stderr).
pub fn git(dir: &Path, args: &[&str]) -> (bool, String) {
    let base = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    let out = Command::new("git")
        .args(base)
        .args(args)
        .current_dir(dir)
        .output();
    let out = out.unwrap_or_else(|e| panic!("git is needed: {e}"));
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}

/// Copies the file or folder `from` to `to`.
pub fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        assert!(fs::create_dir_all(to).is_ok());
        for e in fs::read_dir(from).into_iter().flatten().flatten() {
            copy(&e.path(), &to.join(e.file_name()));
        }
    } else if let Some(parent) = to.parent() {
        assert!(fs::create_dir_all(parent).is_ok());
        assert!(fs::copy(from, to).is_ok());
    }
}

/// An empty temporary folder for the test `name`, with `parts` of this tree copied in.
pub fn folder(name: &str, parts: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("parallel-issues-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    assert!(fs::create_dir_all(&dir).is_ok());
    for part in parts {
        copy(&root().join(part), &dir.join(part));
    }
    dir
}

/// Makes `dir` a repository whose `main` holds every file in it.
pub fn commit_main(dir: &Path) {
    assert!(git(dir, &["init", "-q", "-b", "main"]).0);
    assert!(git(dir, &["add", "-A"]).0);
    assert!(git(dir, &["commit", "-q", "-m", "base"]).0);
}

/// A branch from `main` that adds (or replaces) `files` and commits.
pub fn branch(dir: &Path, name: &str, files: &[(&str, &str)]) {
    assert!(git(dir, &["checkout", "-q", "-b", name, "main"]).0);
    for (path, text) in files {
        assert!(fs::create_dir_all(dir.join(path).parent().unwrap_or(dir)).is_ok());
        assert!(fs::write(dir.join(path), text).is_ok());
    }
    assert!(git(dir, &["add", "-A"]).0);
    assert!(git(dir, &["commit", "-q", "-m", name]).0);
}
