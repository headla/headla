//! The case behind issue #295, built in a temporary repository: two branches that each add a step and a change log entry merge without a conflict,
//! the build finds both steps from the files alone, and the release writes both entries; and the same two branches editing one line of a shared
//! file do conflict (so this harness would see a conflict). See `parallel_issues.rs` for the rules of the tree.

mod parallel_common;
mod python_common;

use headla_registry_build::steps::generate_steps;
use parallel_common::{branch, commit_main, folder, git};
use python_common::python;
use std::fs;
use std::path::PathBuf;

/// A repository with the shared files of this tree, committed on `main`.
fn base(name: &str) -> PathBuf {
    let dir = folder(
        name,
        &[
            "crates/check/src",
            "crates/check/build.rs",
            "CHANGELOG.md",
            "changelog.d/README.md",
            ".github/scripts/changelog.py",
        ],
    );
    // A fixed change log, so the tests do not depend on what the live one holds today: Unreleased has Changed and Fixed, no Deprecated.
    assert!(fs::write(dir.join("CHANGELOG.md"), CHANGELOG).is_ok());
    commit_main(&dir);
    dir
}

const CHANGELOG: &str = "# Changelog\n\n## Unreleased\n\n### Changed\n- **Old change** (#1). Text.\n\n### Fixed\n- **Old fix** (#2). Text.\n\n## 1.0.0 - 2026-01-01\n\n### Added\n- First.\n";

const STEP: &str = "//! A step.\npub const AUTO: &[crate::steps::Auto] = &[];\n";

/// The heading of the section of the change log that holds each of the three entries of the merge test.
fn assert_sections(log: &str) {
    let section = |text: &str, mark: &str| {
        text.find(mark).map(|at| {
            text[..at]
                .rfind("\n### ")
                .map(|h| text[h + 1..].lines().next().unwrap_or("").to_string())
        })
    };
    assert_eq!(
        section(log, "**One** (#9001)"),
        Some(Some("### Added".to_string()))
    );
    assert_eq!(
        section(log, "**Two** (#9002)"),
        Some(Some("### Fixed".to_string()))
    );
    assert_eq!(
        section(log, "**Three** (#9003)"),
        Some(Some("### Deprecated".to_string()))
    );
    // A heading that was missing is written in the order of SECTIONS in `changelog.py` (Changed, Deprecated, Fixed), not at the top.
    let unreleased = log.split("\n## ").nth(1).unwrap_or_default();
    let at = |h: &str| unreleased.find(h).unwrap_or(usize::MAX);
    assert!(
        at("### Changed") < at("### Deprecated") && at("### Deprecated") < at("### Fixed"),
        "the headings are out of the order of SECTIONS:\n{unreleased}"
    );
}

#[test]
fn two_branches_that_each_add_a_step_and_an_entry_merge_and_the_build_and_the_release_find_both() {
    let dir = base("merge");
    branch(
        &dir,
        "one",
        &[
            ("crates/check/src/steps/items/step_one.rs", STEP),
            (
                "changelog.d/9001-one.added.md",
                "- **One** (#9001). The first.\n",
            ),
        ],
    );
    branch(
        &dir,
        "two",
        &[
            ("crates/check/src/steps/items/step_two.rs", STEP),
            (
                "changelog.d/9002-two.fixed.md",
                "- **Two** (#9002). The second.\n",
            ),
            (
                "changelog.d/9003-three.deprecated.md",
                "- **Three** (#9003). The third.\n",
            ),
        ],
    );
    assert!(git(&dir, &["checkout", "-q", "one"]).0);
    let (merged, said) = git(&dir, &["merge", "--no-edit", "two"]);
    assert!(merged, "the two branches conflict:\n{said}");
    // The build finds both steps from the files alone.
    let out = dir.join("out");
    assert!(fs::create_dir_all(&out).is_ok());
    assert!(generate_steps(&dir, &out, "crates/check/src/steps").is_ok());
    let items = fs::read_to_string(out.join("steps_items.rs")).unwrap_or_default();
    assert!(
        items.contains("all.extend(step_one::AUTO);")
            && items.contains("all.extend(step_two::AUTO);"),
        "{items}"
    );
    // The release writes both entries and takes the files away.
    let (ok, said) = python(&[".github/scripts/changelog.py", "release"], &dir);
    assert!(ok, "{said}");
    let log = fs::read_to_string(dir.join("CHANGELOG.md")).unwrap_or_default();
    for entry in ["**One** (#9001)", "**Two** (#9002)", "**Three** (#9003)"] {
        assert!(log.contains(entry), "{entry} is not in the change log");
    }
    assert_sections(&log);
    assert!(!dir.join("changelog.d/9001-one.added.md").exists());
    assert!(!dir.join("changelog.d/9003-three.deprecated.md").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_same_two_branches_do_conflict_when_both_edit_one_line_of_a_shared_file() {
    let dir = base("conflict");
    let edit = |name: &str, line: &str| {
        assert!(git(&dir, &["checkout", "-q", "-b", name, "main"]).0);
        let text = fs::read_to_string(dir.join("CHANGELOG.md")).unwrap_or_default();
        let at = text
            .find("### Changed\n")
            .map_or(0, |a| a + "### Changed\n".len());
        assert!(fs::write(
            dir.join("CHANGELOG.md"),
            format!("{}{line}\n{}", &text[..at], &text[at..])
        )
        .is_ok());
        assert!(git(&dir, &["commit", "-q", "-am", name]).0);
    };
    edit("one", "- One.");
    edit("two", "- Two.");
    assert!(git(&dir, &["checkout", "-q", "one"]).0);
    assert!(
        !git(&dir, &["merge", "--no-edit", "two"]).0,
        "an edit of the same line must conflict, or this harness sees nothing"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_script_refuses_a_file_that_is_named_or_written_wrong() {
    let dir = base("script");
    for (name, text) in [
        ("123-x.added.md", "no list item\n"),
        ("x.added.md", "- fine\n"),
        ("1-x.unknown.md", "- fine\n"),
        ("1-y.added.md", "- one\n- two\n"),
        ("1-z.deprecated.md", "- fine\n"),
    ] {
        assert!(fs::write(dir.join("changelog.d").join(name), text).is_ok());
    }
    let (ok, said) = python(&[".github/scripts/changelog.py", "check"], &dir);
    assert!(!ok);
    for name in [
        "123-x.added.md",
        "x.added.md",
        "1-x.unknown.md",
        "1-y.added.md",
    ] {
        assert!(said.contains(name), "{name} is not named in: {said}");
    }
    assert!(
        !said.contains("1-z.deprecated.md"),
        "a deprecated entry is a valid file: {said}"
    );
    let _ = fs::remove_dir_all(&dir);
}
