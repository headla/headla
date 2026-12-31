//! The self-test in shards as a person runs it (issue #1062): the program is started with `--shards`, and the tests read its exit code
//! and the report it wrote. The unit tests beside `src/shards/` hold the planner, the places and the joining of reports.

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// An address where nothing listens: a connection to it is refused at once.
const NOBODY: &str = "127.0.0.1:1";

/// The self-test program with a report file of its own, which is not there yet. It runs in the workspace folder, whose `shots/` is
/// git-ignored: the steps write their pictures there.
fn program(report: &str) -> (Command, PathBuf) {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(report);
    let _ = std::fs::remove_file(&file);
    let mut program = Command::new(env!("CARGO_BIN_EXE_headla-check"));
    program
        .env_remove("HEADLA_CHECK_SHARD")
        .current_dir(headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../.."));
    (program, file)
}

/// Wait for the program to end; one that runs longer than `limit` is ended, and the test fails.
fn ended(mut child: Child, limit: Duration) -> ExitStatus {
    let began = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if began.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the self-test still ran after {} s", limit.as_secs());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The report in `file`.
fn report(file: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

/// Every step of a report with its result, and what a failed one says. A step that is there twice fails the test.
fn results(report: &Value) -> BTreeMap<String, Result<(), String>> {
    let mut all = BTreeMap::new();
    for step in report["steps"].as_array().unwrap() {
        let name = step["step"].as_str().unwrap().to_string();
        let result = match step["passed"].as_bool().unwrap() {
            true => Ok(()),
            false => Err(step["detail"].as_str().unwrap().to_string()),
        };
        assert!(
            all.insert(name.clone(), result).is_none(),
            "{name} is in the report twice"
        );
    }
    all
}

/// The notes of a report that say what shard `k` did.
fn notes_of(report: &Value, k: usize) -> Vec<&str> {
    let start = format!("shard {k}: ");
    let notes = report["notes"].as_array().unwrap().iter();
    notes
        .filter_map(Value::as_str)
        .filter(|note| note.starts_with(&start))
        .collect()
}

/// The closest test, `a_shard_that_wrote_no_report_or_left_a_step_out_fails_those_steps` (`src/shards/join.rs`), joins reports made up in
/// the test; this one starts the program, whose shard 0 is a process that writes its own failed report and whose shard 1 cannot start.
#[test]
fn a_run_whose_shards_reach_no_database_fails_every_step_once_and_says_why() {
    let (mut run, file) = program("no-database.json");
    let child = run
        .args(["--shards", "2"])
        .arg(&file)
        .env("DATABASE_URL", format!("postgres://me@{NOBODY}/headla"))
        .env("REDIS_URL", format!("redis://{NOBODY}/0"))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    assert_eq!(ended(child, Duration::from_secs(60)).code(), Some(1));
    let report = report(&file);
    let steps = results(&report);
    assert!(steps.contains_key("login") && steps.contains_key("table"));
    let unread = |k: usize| format!("shard {k} ended without a result for this step");
    let (mut own, mut missing) = (0, 0);
    for (name, result) in &steps {
        let why = result.as_ref().expect_err(name);
        assert_ne!(why, &unread(0), "{name}: no report of shard 0");
        if why == &unread(1) {
            missing += 1;
        } else {
            own += 1;
        }
    }
    assert!(own > 0 && missing > 0, "shard 0: {own}, shard 1: {missing}");
    let refused = notes_of(&report, 1).concat();
    assert!(refused.contains("the database of shard 1"), "{refused}");
}

/// The closest test, `a_run_whose_shards_reach_no_database_fails_every_step_once_and_says_why`, has no server that could be left behind;
/// this one starts one shard as a run does and closes its input, as the end of that run would.
#[test]
#[ignore = "starts a server in its own process (PostgreSQL and Redis) and the test browser; the cloud runs it"]
fn a_shard_ends_without_a_report_when_the_run_that_started_it_is_gone() {
    let (mut shard, file) = program("orphan.json");
    let mut child = shard
        .args(["--only", "table", "--full-self-test"])
        .arg(&file)
        .env("HEADLA_CHECK_SHARD", "0")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdin.take());
    assert_eq!(ended(child, Duration::from_secs(60)).code(), Some(1));
    assert!(!file.exists(), "the shard ran its steps to the end");
}

/// The full self-test in `shards` shards: its report, after the exit code said that every step passed.
fn full_run(shards: usize) -> Value {
    let (mut run, file) = program(&format!("shards-{shards}.json"));
    let child = run
        .args(["--shards", &shards.to_string()])
        .arg(&file)
        .spawn()
        .unwrap();
    let status = ended(child, Duration::from_secs(60 * 60));
    let report = report(&file);
    let failed: Vec<_> = results(&report)
        .into_iter()
        .filter(|(_, result)| result.is_err())
        .collect();
    assert!(failed.is_empty(), "with --shards {shards}: {failed:#?}");
    assert_eq!(status.code(), Some(0), "with --shards {shards}");
    report
}

/// The closest test, `every_step_is_in_exactly_one_shard_and_the_pinned_ones_are_in_shard_0` (`src/shards/split_tests.rs`), checks the
/// plan and runs no step; this one runs every step on the demo data, in four shards and in one.
#[test]
#[ignore = "runs the whole self-test twice (about 30 minutes, 12 cores); the cloud runs it"]
fn four_shards_and_one_shard_pass_the_same_steps() {
    let (four, one) = (full_run(4), full_run(1));
    assert_eq!(results(&four), results(&one));
    for k in 0..4 {
        assert_eq!(notes_of(&four, k).len(), 1, "shard {k} ran");
    }
    let took = |report: &Value| report["total_ms"].as_u64().unwrap() / 1000;
    println!("four shards: {} s, one: {} s", took(&four), took(&one));
}
