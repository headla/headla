//! The rulesets for the public repository (issue #213): the files that are imported at launch say what the
//! launch issue says, and the checks they require are the jobs of the CI workflow. `apply_rulesets.py` puts the
//! files on the live repository, updating a ruleset of the same name (issue #775); until it has run, a renamed
//! check keeps its old name through a CI job that follows the renamed one (`merge_gate_paths.rs`).

mod merge_gate_helpers;

use headla_arch::source_scan::root;
use merge_gate_helpers::{run, scratch};
use std::fs;
use std::path::Path;

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

fn ruleset(file: &str) -> serde_json::Value {
    serde_json::from_str(&read(&format!(".github/rulesets/{file}"))).unwrap_or_default()
}

fn rule_types(set: &serde_json::Value) -> Vec<String> {
    set["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["type"].as_str().map(String::from))
        .collect()
}

/// The `name:` of every job of the CI workflow.
fn job_names(ci: &str) -> Vec<String> {
    let jobs = ci.split("\njobs:\n").nth(1).unwrap_or("");
    jobs.lines()
        .filter_map(|l| l.strip_prefix("    name: "))
        .map(|n| n.trim().to_string())
        .collect()
}

#[test]
fn the_ruleset_of_main_asks_for_a_reviewed_pull_request_and_the_checks_and_nothing_that_loses_merge_commits(
) {
    let set = ruleset("main.json");
    assert_eq!(
        (set["target"].as_str(), set["enforcement"].as_str()),
        (Some("branch"), Some("active"))
    );
    assert_eq!(
        set["conditions"]["ref_name"]["include"],
        serde_json::json!(["~DEFAULT_BRANCH"])
    );
    assert_eq!(
        set["bypass_actors"],
        serde_json::json!([]),
        "nobody goes round it"
    );
    let types = rule_types(&set);
    for need in [
        "pull_request",
        "required_status_checks",
        "deletion",
        "non_fast_forward",
    ] {
        assert!(
            types.iter().any(|t| t == need),
            "main.json has no {need} rule"
        );
    }
    assert!(
        !types.iter().any(|t| t == "required_linear_history"),
        "merge commits are kept"
    );
    let pull = set["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["type"] == "pull_request");
    let p = &pull.map_or(serde_json::Value::Null, |r| r["parameters"].clone());
    // One maintainer: GitHub counts no approval of one's own change, so a wish for one would block every merge (docs/launch-protections.md).
    assert_eq!(p["required_approving_review_count"], 0);
    assert_eq!(p["require_code_owner_review"], false);
    assert_eq!(p["required_review_thread_resolution"], true);
}

#[test]
fn the_required_checks_are_the_jobs_of_the_ci_workflow() {
    let set = ruleset("main.json");
    let checks = set["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["type"] == "required_status_checks")
        .map_or(serde_json::Value::Null, |r| {
            r["parameters"]["required_status_checks"].clone()
        });
    let required: Vec<String> = checks
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["context"].as_str().map(String::from))
        .collect();
    let jobs = job_names(&read(".github/workflows/ci.yml"));
    assert!(jobs.len() >= 9, "{jobs:?}");
    for name in &required {
        assert!(
            jobs.contains(name),
            "`{name}` is not a job of ci.yml: a check that never reports blocks every merge"
        );
    }
    for name in &jobs {
        // The advisory database changes without a change of ours, so that job reports but does not block.
        assert!(
            required.contains(name) || name == "cargo audit",
            "the job `{name}` is not required"
        );
    }
}

#[test]
fn only_maintainers_create_release_tags_and_a_tag_is_never_moved_or_deleted() {
    let set = ruleset("tags.json");
    assert_eq!(set["target"], "tag");
    assert_eq!(
        set["conditions"]["ref_name"]["include"],
        serde_json::json!(["refs/tags/v*"])
    );
    let types = rule_types(&set);
    for need in ["creation", "update", "deletion", "non_fast_forward"] {
        assert!(
            types.iter().any(|t| t == need),
            "tags.json has no {need} rule"
        );
    }
    let bypass = set["bypass_actors"].as_array().cloned().unwrap_or_default();
    assert_eq!(bypass.len(), 1, "one group may create a tag");
    assert_eq!(bypass[0]["actor_type"], "RepositoryRole");
    assert_eq!(bypass[0]["actor_id"], 5, "the repository admin role");
}

#[test]
fn the_job_names_are_read_from_a_workflow() {
    let ci = "name: CI\njobs:\n  a:\n    name: First\n    runs-on: x\n  b:\n    name: Second one\n";
    assert_eq!(job_names(ci), ["First", "Second one"]);
    assert!(job_names("name: none\n").is_empty());
}

/// A `gh` that logs its arguments to `gh.log` in its folder and lists one live ruleset, `main` with the id 7;
/// with `GH_FAIL` set it refuses the listing.
const FAKE_GH: &str = r#"#!/bin/sh
echo "$*" >> "$(dirname "$0")/gh.log"
case "$*" in
  "api repos/{owner}/{repo}/rulesets?includes_parents=false")
    [ -n "$GH_FAIL" ] && { echo "HTTP 403" >&2; exit 1; }
    echo '[{"id": 7, "name": "main"}, {"id": 9, "name": "other"}]' ;;
esac
"#;

// A new test (issue #775): the closest is `the_required_checks_are_the_jobs_of_the_ci_workflow`, which reads the
// files only; this one runs the script that puts them live, with a planted `gh`, which no test here does.
#[test]
fn applying_the_rulesets_updates_the_live_one_of_the_same_name_and_creates_the_rest() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("rulesets-apply");
    assert!(fs::write(dir.join("gh"), FAKE_GH).is_ok());
    assert!(fs::set_permissions(dir.join("gh"), fs::Permissions::from_mode(0o755)).is_ok());
    let path = std::env::var("PATH").unwrap_or_default();
    let path = format!("{}:{path}", dir.display());
    let script = root().join(".github/scripts/apply_rulesets.py");
    let args = ["-I", script.to_str().unwrap_or_default()];
    let (code, said) = run(&dir, "python3", &args, &[("PATH", Path::new(&path))]);
    assert_eq!(code, 0, "{said}");
    let folder = root().join(".github/rulesets");
    let folder = folder.canonicalize().unwrap_or(folder);
    let log = fs::read_to_string(dir.join("gh.log")).unwrap_or_default();
    let main = format!(
        "api --method PUT repos/{{owner}}/{{repo}}/rulesets/7 --input {}",
        folder.join("main.json").display()
    );
    let tags = format!(
        "api --method POST repos/{{owner}}/{{repo}}/rulesets --input {}",
        folder.join("tags.json").display()
    );
    assert!(log.contains(&main) && log.contains(&tags), "{log}");
    assert_eq!(
        log.lines().count(),
        3,
        "one listing and one call per file: {log}"
    );
    assert!(
        said.contains("updated main (id 7)") && said.contains("created release tags"),
        "{said}"
    );
    // A listing GitHub refuses changes nothing and fails the step.
    assert!(fs::remove_file(dir.join("gh.log")).is_ok());
    let envs = [("PATH", Path::new(&path)), ("GH_FAIL", Path::new("1"))];
    let (code, said) = run(&dir, "python3", &args, &envs);
    assert_ne!(code, 0, "{said}");
    assert!(said.contains("HTTP 403"), "{said}");
    let log = fs::read_to_string(dir.join("gh.log")).unwrap_or_default();
    assert_eq!(
        log.lines().count(),
        1,
        "nothing is sent after a refused listing: {log}"
    );
}
