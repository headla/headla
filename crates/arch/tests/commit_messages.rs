//! Commit messages follow Conventional Commits 1.0.0 (issue #92): `.github/scripts/check-commits.sh BASE HEAD`
//! refuses every commit between the two whose subject is not `type(scope)!: description` with one of the agreed
//! types, names each offending commit, and leaves merge commits out; CI runs it in the `dco` job on the commits
//! of the pull request, and CONTRIBUTING.md lists it with the other checks before a pull request.
//!
//! Closest tests: `merge_gate_pins.rs` (runs `check-pins.sh` on a planted repository) and `repository.rs`
//! (reads the `dco` job). Neither can be extended: the first runs
//! another script, and the second is at 291 of its 300 lines.

mod merge_gate_helpers;

use headla_arch::source_scan::root;
use merge_gate_helpers::{commit, planted, run, Scratch};
use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const SCRIPT: &str = ".github/scripts/check-commits.sh";

/// A planted repository whose branch `change` holds one commit for each of `subjects` (after `main`).
fn branch_with(name: &str, subjects: &[&str]) -> Scratch {
    let dir = planted(name, &[]);
    for (n, subject) in subjects.iter().enumerate() {
        let file = format!("f{n}.txt");
        commit(&dir, &[(file.as_str(), subject)], subject);
    }
    dir
}

/// Run the check (this tree's copy of the script) on `main..HEAD` of `dir`; (exit code, what it said).
fn check(dir: &Scratch) -> (i32, String) {
    let script = root().join(SCRIPT).display().to_string();
    run(dir.as_ref(), "sh", &[&script, "main", "HEAD"], &[])
}

#[test]
fn a_commit_fixed_stuff_fails_the_check_with_a_clear_message() {
    let dir = branch_with(
        "commits-bad",
        &["fix(api): read the range header", "fixed stuff"],
    );
    let (code, said) = check(&dir);
    assert_eq!(code, 1, "{said}");
    let (_, sha) = run(dir.as_ref(), "git", &["rev-parse", "--short", "HEAD"], &[]);
    assert!(
        said.contains(&format!("{} \"fixed stuff\"", sha.trim())),
        "the message names the commit and its subject: {said}"
    );
    assert!(said.contains("Conventional Commits"), "{said}");
    assert!(
        !said.contains("read the range header"),
        "only the offending commit is named: {said}"
    );
}

#[test]
fn conventional_subjects_pass_the_check() {
    let good = [
        "fix(api): read the range header",
        "feat!: drop the old route",
        "feat(files-2)!: stream large files",
        "docs: explain the pins",
        "style: format",
        "refactor: split the router",
        "perf: cache the schema",
        "test: cover the range header",
        "build: pin the toolchain",
        "ci: check commit messages",
        "chore: tidy",
        "revert: undo the cache",
    ];
    let dir = branch_with("commits-good", &good);
    let (code, said) = check(&dir);
    assert_eq!(code, 0, "{said}");
}

#[test]
fn near_misses_fail_the_check_each_named() {
    let bad = [
        "Fix: capital type",
        "fix(API): upper-case scope",
        "fix:no space",
        "fix(): empty scope",
        "feature: unknown type",
        "fix:",
        "fix!(api): bang before the scope",
    ];
    let dir = branch_with("commits-near", &bad);
    let (code, said) = check(&dir);
    assert_eq!(code, 1, "{said}");
    for subject in bad {
        assert!(
            said.contains(&format!("\"{subject}\"")),
            "`{subject}` is not named: {said}"
        );
    }
}

/// Run git in `dir` as a test author; fails with what git said.
fn git(dir: &Scratch, args: &[&str]) {
    let id = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let (code, said) = run(dir.as_ref(), "git", &[&id[..], args].concat(), &[]);
    assert_eq!(code, 0, "{said}");
}

#[test]
fn merge_commits_are_left_out_of_the_check() {
    let dir = branch_with("commits-merge", &["feat: one"]);
    git(&dir, &["checkout", "-q", "-b", "side", "main"]);
    commit(&dir, &[("side.txt", "x")], "fix: side");
    git(&dir, &["checkout", "-q", "change"]);
    git(
        &dir,
        &[
            "merge",
            "-q",
            "--no-ff",
            "side",
            "-m",
            "Merge branch 'side'",
        ],
    );
    let (code, said) = check(&dir);
    assert_eq!(code, 0, "a merge commit is not checked: {said}");
}

#[test]
fn ci_checks_the_commits_of_every_pull_request_and_contributing_lists_the_script() {
    let ci = read(".github/workflows/ci.yml");
    let dco = ci.split("\n  dco:").nth(1).unwrap_or("");
    let step = dco
        .split("- name: Every commit subject follows Conventional Commits")
        .nth(1)
        .unwrap_or_else(|| panic!("the dco job has no Conventional Commits step: {dco}"));
    let step = step.split("- name:").next().unwrap_or(step);
    for need in [
        "BASE: ${{ github.event.pull_request.base.sha }}",
        "HEAD: ${{ github.event.pull_request.head.sha }}",
        "run: sh .github/scripts/check-commits.sh \"$BASE\" \"$HEAD\"",
    ] {
        assert!(step.contains(need), "the step lacks `{need}`: {step}");
    }
    assert!(!step.contains("uses:"), "a shell step, no action: {step}");
    let contributing = read("CONTRIBUTING.md");
    assert!(
        contributing.contains("    .github/scripts/check-commits.sh"),
        "CONTRIBUTING.md lists the script before a pull request"
    );
}
