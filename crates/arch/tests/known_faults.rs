//! A known fault in a library is found within a day (issues #868 and #1510): the cargo deny check of every change, and the daily
//! workflow `advisories.yml`, whose script `.github/scripts/advisories.py` checks `main` and the last release and opens one issue
//! for each fault. The script runs here in a planted repository, with stand-ins for `cargo` and `gh`.
//!
//! The closest tests are `every_workflow_asks_for_the_least_it_needs` in `repository.rs` (the top-level rights of every workflow;
//! that file is at its size limit) and `each_job_asks_only_for_the_writes_it_makes` in `release_workflow.rs` (only the release's jobs).

mod merge_gate_helpers;
mod release_common;
#[path = "known_faults/severity.rs"]
mod severity;
#[path = "known_faults/unfinished.rs"]
mod unfinished;

use headla_arch::source_scan::root;
use merge_gate_helpers::{commit, planted, run, write, Scratch};
use release_common::{jobs, read};
use std::path::Path;

/// What `cargo deny --format json` 0.22.0 writes for a known fault, shortened to the fields the script reads.
const SMALLVEC: &str = r#"{"fields":{"advisory":{"id":"RUSTSEC-2021-0003","package":"smallvec","title":"Buffer overflow in\n@someone `insert_many`","cvss":"CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"},"code":"vulnerability","graphs":[{"Krate":{"name":"smallvec","version":"1.6.0"}}],"message":"Buffer overflow","severity":"error"},"type":"diagnostic"}"#;
const ATTY: &str = r#"{"fields":{"advisory":{"id":"RUSTSEC-2024-0375","package":"atty","title":"`atty` is unmaintained","cvss":null},"code":"unmaintained","graphs":[{"Krate":{"name":"atty","version":"0.2.14"}}],"message":"`atty` is unmaintained","severity":"error"},"type":"diagnostic"}"#;
const YANKED: &str = r#"{"fields":{"code":"yanked","graphs":[{"Krate":{"name":"futures-util","version":"0.3.30"}}],"message":"detected yanked crate","severity":"error"},"type":"diagnostic"}"#;
const WARNING: &str = r#"{"fields":{"code":"advisory-not-detected","graphs":[],"message":"not met","severity":"warning"},"type":"diagnostic"}"#;
const OFFLINE: &str =
    r#"{"fields":{"level":"ERROR","message":"failed to fetch the database"},"type":"log"}"#;

/// Answers with the file `said` beside the manifest it is given, and fails when that file has an error, as cargo deny does.
const CARGO: &str = r#"#!/bin/sh
echo "cargo $*" >> "$LOG"
said="$(dirname "$4")/said"
cat "$said" >&2
! grep -qE '"severity":"error"|"level":"ERROR"' "$said"
"#;

/// Keeps the opened issues in a file: `issue list` prints their titles, `issue create --title T ...` adds one.
const GH: &str = r#"#!/bin/sh
echo "gh $*" >> "$LOG"
case "$2" in
  list) [ ! -e "$ISSUES.broken" ] || exit 1
        sed 's/.*/{"title":"&"}/' "$ISSUES" | paste -sd, - | sed 's/^/[/; s/$/]/' ;;
  create) echo "$4" >> "$ISSUES" ;;
esac
"#;

/// A repository whose commits hold what cargo deny says of them: one tagged commit for each of `tags`, then `main`.
fn project(name: &str, tags: &[(&str, &str)], main: &str) -> Scratch {
    let dir = planted(name, &[]);
    for (tag, said) in tags {
        commit(&dir, &[("said", said), ("at", tag)], "chore: release");
        assert_eq!(run(&dir, "git", &["tag", tag], &[]).0, 0);
    }
    commit(&dir, &[("said", main), ("at", "main")], "chore: main");
    write(
        &dir,
        &[
            ("bin/cargo", CARGO),
            ("bin/gh", GH),
            ("issues", ""),
            ("log", ""),
        ],
    );
    let marked = run(&dir, "chmod", &["+x", "bin/cargo", "bin/gh"], &[]);
    assert_eq!(marked.0, 0, "{}", marked.1);
    dir
}

/// Runs `advisories.py <command>` in `dir`: the exit code and what it said.
fn advisories(dir: &Scratch, command: &str) -> (i32, String) {
    let script = root().join(".github/scripts/advisories.py");
    let path = std::env::var("PATH").unwrap_or_default();
    let path = format!("{}:{path}", dir.join("bin").display());
    let envs = [
        ("PATH", Path::new(&path)),
        ("LOG", &dir.join("log")),
        ("ISSUES", &dir.join("issues")),
        ("GITHUB_REF_NAME", Path::new("main")),
    ];
    let found = dir.join("found.json").display().to_string();
    let script = script.display().to_string();
    run(dir, "python3", &["-I", &script, command, &found], &envs)
}

fn file(dir: &Scratch, name: &str) -> String {
    std::fs::read_to_string(dir.join(name)).unwrap_or_default()
}

#[test]
fn a_known_fault_opens_one_issue_and_the_same_fault_opens_no_second_one() {
    let main = format!("{SMALLVEC}\n{SMALLVEC}\n{WARNING}\n");
    let release = format!("{SMALLVEC}\n{YANKED}\n");
    let dir = project("faults", &[("v0.9.0", ""), ("v0.10.0", &release)], &main);
    let (code, said) = advisories(&dir, "check");
    assert_eq!(code, 1, "a known fault fails the run: {said}");
    assert!(
        said.contains("RUSTSEC-2021-0003") && !said.contains("not met"),
        "{said}"
    );
    for _ in 0..2 {
        let (code, said) = advisories(&dir, "report");
        assert_eq!(code, 0, "{said}");
    }
    let titles = [
        "A known fault in the library smallvec: RUSTSEC-2021-0003",
        "A withdrawn version of a library: futures-util 0.3.30",
    ];
    assert_eq!(file(&dir, "issues").lines().collect::<Vec<_>>(), titles);
    let log = file(&dir, "log");
    for need in [
        "Found in: main, v0.10.0",
        "Found in: v0.10.0\n",
        "smallvec 1.6.0",
        "https://rustsec.org/advisories/RUSTSEC-2021-0003",
        "- Severity: critical (CVSS:3.1/AV:N",
        "- Severity: the maintainer sets it", // of the withdrawn version
        "    Buffer overflow in @someone `insert_many`\n", // a code block: it names nobody and links nothing
        "--state all --app github-actions",
        "--config deny.toml check advisories",
    ] {
        assert!(log.contains(need), "{need:?} is missing in: {log}");
    }
    // A later fault gets an issue of its own beside the first ones.
    write(&dir, &[("said", &format!("{main}{ATTY}\n"))]);
    assert_eq!(advisories(&dir, "check").0, 1);
    assert_eq!(advisories(&dir, "report").0, 0);
    let issues = file(&dir, "issues");
    assert_eq!(issues.lines().count(), 3, "{issues}");
    assert!(
        issues.ends_with("the library atty: RUSTSEC-2024-0375\n"),
        "{issues}"
    );
}

#[test]
fn without_a_fault_the_check_passes_for_main_and_only_the_last_release() {
    let tags = [
        ("v0.9.0", SMALLVEC),
        ("v0.10.0", ""),
        ("v0.11.0-rc.1", ATTY),
    ];
    let dir = project("clean", &tags, WARNING);
    let (code, said) = advisories(&dir, "check");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("main: no known fault") && said.contains("v0.10.0: no known fault"));
    assert_eq!(
        file(&dir, "log").lines().count(),
        2,
        "main and the last release"
    );
    assert_eq!(advisories(&dir, "report").0, 0);
    assert!(!file(&dir, "log").contains("gh "), "nothing to report");
    let unreleased = project("unreleased", &[], "");
    let (code, said) = advisories(&unreleased, "check");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("no release yet"), "{said}");
}

#[test]
fn a_check_that_cannot_run_fails_and_opens_no_issue_for_itself() {
    let dir = project("offline", &[("v0.10.0", SMALLVEC)], OFFLINE);
    let (code, said) = advisories(&dir, "check");
    assert_eq!(code, 2, "{said}");
    assert!(said.contains("failed to fetch the database"), "{said}");
    // When the open issues cannot be read, none is opened: it could be the second one.
    write(&dir, &[("issues.broken", "")]);
    assert_ne!(advisories(&dir, "report").0, 0);
    assert_eq!(file(&dir, "issues"), "");
    assert!(std::fs::remove_file(dir.join("issues.broken")).is_ok());
    assert_eq!(advisories(&dir, "report").0, 0);
    assert_eq!(
        file(&dir, "issues").lines().count(),
        1,
        "the fault of the release"
    );
}

/// The rights a workflow text gives (`  issues: write`), without the comments.
fn rights(text: &str) -> Vec<&str> {
    let lines = text
        .lines()
        .map(|l| l.split(" #").next().unwrap_or(l).trim());
    lines
        .filter(|l| l.ends_with(": read") || l.ends_with(": write") || l.ends_with("-all"))
        .collect()
}

#[test]
fn the_advisories_are_read_every_day_with_no_more_rights_than_one_issue_needs() {
    let text = read(".github/workflows/advisories.yml");
    let cron = text
        .split("\n  schedule:\n    - cron: \"")
        .nth(1)
        .unwrap_or("");
    let cron: Vec<&str> = cron.split('"').next().unwrap_or("").split(' ').collect();
    assert!(
        cron.len() == 5 && cron[2..] == ["*", "*", "*"],
        "every day: {cron:?}"
    );
    assert!(
        cron[..2].iter().all(|n| n.parse::<u8>().is_ok()),
        "once a day: {cron:?}"
    );
    let all = jobs(&text);
    assert_eq!(all.len(), 1, "one job");
    let top = text.split("\njobs:").next().unwrap_or("");
    assert_eq!(rights(top), ["contents: read"]);
    assert_eq!(rights(&all[0].1), ["contents: read", "issues: write"]);
    let uses: Vec<&str> = text.lines().filter(|l| l.contains("uses:")).collect();
    assert!(!uses.is_empty());
    for line in uses {
        let commit = line.split('@').nth(1).unwrap_or("");
        let commit = commit.split(' ').next().unwrap_or("");
        assert!(
            commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()),
            "an action without its commit: {line}"
        );
    }
    for need in [
        "persist-credentials: false",
        "fetch-depth: 0",
        "advisories.py check",
        "advisories.py report",
        "tool: cargo-deny@0.22.0",
    ] {
        assert!(text.contains(need), "advisories.yml lacks {need}");
    }
    assert_eq!(
        text.matches("github.token").count(),
        1,
        "only the step that opens the issue"
    );
}

/// The value of `key` in the `[section]` table of a TOML file, quotes removed; `None` when either is missing.
fn toml_value(text: &str, section: &str, key: &str) -> Option<String> {
    let table = text.split(&format!("[{section}]")).nth(1)?;
    let table = table.split("\n[").next().unwrap_or(table);
    table.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == key).then(|| value.trim().trim_matches('"').to_string())
    })
}

// Issue #868: a new test, not an extension of
// `dependencies_are_updated_weekly_in_one_pull_request_for_each_ecosystem_and_keep_their_exact_pins` in `repository.rs` (the
// closest one): that test reads only the Dependabot file, and this rule lives in the cargo deny configuration CI runs.
#[test]
fn a_yanked_crate_fails_the_cargo_deny_check_in_ci() {
    let deny = read("deny.toml");
    assert_eq!(
        toml_value(&deny, "advisories", "yanked").as_deref(),
        Some("deny"),
        "deny.toml: a yanked crate must fail `cargo deny check`, not only warn"
    );
    assert!(read(".github/workflows/ci.yml").contains("cargo deny check"));
    let planted = "[bans]\nyanked = \"deny\"\n[advisories]\nyanked = \"warn\"\n";
    assert_eq!(
        toml_value(planted, "advisories", "yanked").as_deref(),
        Some("warn")
    );
}
