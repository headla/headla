//! The jobs that run the self-test's own tests, the ones that are `#[ignore]` in the plain test run because they start a server and the
//! test browser: CI runs them with every change, all but one, and the weekly job runs that one (issues #865 and #1104). Both fetch the test browser first.

use headla_arch::source_scan::root;
use std::fs;

/// The one test CI leaves out: it needs twelve cores.
const LEFT_OUT: &str = "four_shards_and_one_shard_pass_the_same_steps";

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// The commands of a workflow that run tests of `headla-check`, spaces at the ends removed.
fn test_commands(workflow: &str) -> Vec<&str> {
    let lines = workflow.lines().map(str::trim);
    lines
        .filter(|line| !line.starts_with('#') && line.contains("cargo test -p headla-check"))
        .collect()
}

// The self-test job runs the ignored tests one at a time (they share the database), or they could never fail (issue #865). The whole
// line is compared, so any other `--skip` or filter fails here (issue #1104).
#[test]
fn the_self_test_job_runs_the_ignored_tests_of_the_self_test() {
    let ci = read(".github/workflows/ci.yml");
    let job = ci.split("\n  self-test:").nth(1).unwrap_or("");
    let job = job.split("\n  deny:").next().unwrap_or("");
    let all_but_one = format!(
        "cargo test -p headla-check --locked -- --ignored --test-threads=1 --skip {LEFT_OUT}"
    );
    assert_eq!(
        test_commands(job),
        [all_but_one],
        "the self-test job runs every ignored test of headla-check but the one shards.yml runs"
    );
}

// The closest test is the one above; it cannot be extended, because it reads the job that leaves this test out.
#[test]
fn the_test_that_ci_leaves_out_runs_every_week() {
    let weekly = read(".github/workflows/shards.yml");
    assert!(
        weekly.contains("\n  schedule:\n    - cron: "),
        "no schedule"
    );
    let the_one = format!(
        "cargo test -p headla-check --locked --test shards -- --ignored --nocapture --exact {LEFT_OUT}"
    );
    assert_eq!(test_commands(&weekly), [the_one]);
    // `--skip` and `--exact` match nothing, without an error, when the test has another name.
    let tests = read("crates/check/tests/shards.rs");
    assert!(
        tests.contains(&format!("\nfn {LEFT_OUT}()")),
        "there is no test {LEFT_OUT}"
    );
}

/// Whether `workflow` runs the self-test without fetching its test browser before.
fn lacks_the_test_browser(workflow: &str) -> bool {
    let fetched = workflow.find("run: sh .github/scripts/test-browser.sh ");
    let runs = ["cargo run -p headla-check", "cargo test -p headla-check"];
    let first = runs.iter().filter_map(|run| workflow.find(run)).min();
    fetched.is_none() || fetched > first || workflow.contains("google-chrome")
}

// The self-test never drives a person's own Google Chrome, and the one of a GitHub runner looks like that, so every step failed there
// (issue #2050). The tests above read which tests a job runs, not what the job prepares.
#[test]
fn the_jobs_of_the_self_test_fetch_a_test_browser_first() {
    let ci = read(".github/workflows/ci.yml");
    let weekly = read(".github/workflows/shards.yml");
    assert!(!lacks_the_test_browser(&ci), "ci.yml");
    assert!(!lacks_the_test_browser(&weekly), "shards.yml");
    let fetch = "run: sh .github/scripts/test-browser.sh x\n";
    let run = "cargo run -p headla-check\ncargo test -p headla-check\n";
    assert!(!lacks_the_test_browser(&format!("{fetch}{run}")));
    assert!(lacks_the_test_browser(run));
    assert!(lacks_the_test_browser(&format!("{run}{fetch}")));
    let own = format!("{fetch}command -v google-chrome\n{run}");
    assert!(lacks_the_test_browser(&own));
}
