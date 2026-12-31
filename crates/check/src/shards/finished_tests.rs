//! Tests of the end of a shard (issue #1104): what the run says about one that was killed, crashed or left no report that can be read.

use super::*;
use serde_json::json;

/// What the run makes of a shard whose process runs the shell command `does`, with its report file as `$0`.
async fn after(name: &str, does: &str) -> (Option<Value>, Option<String>) {
    let file =
        std::env::temp_dir().join(format!("headla-ended-{}-{name}.json", std::process::id()));
    let files = file.with_extension("files");
    std::fs::create_dir_all(files.join("of a shard")).unwrap();
    let child = Command::new("sh")
        .args(["-c", does])
        .arg(&file)
        .stdin(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| e.to_string());
    let mut shard = Running {
        own: vec!["table"],
        file: file.clone(),
        files_dir: Some(files.clone()),
        child,
    };
    let limit = std::time::Duration::from_secs(20);
    let ended = tokio::time::timeout(limit, finished(&mut shard)).await;
    assert!(!file.exists(), "{name}: the report file is left behind");
    assert!(
        !files.exists(),
        "{name}: the files of the shard are left behind"
    );
    ended.unwrap()
}

/// The closest test, `a_shard_that_wrote_no_report_or_left_a_step_out_fails_those_steps` (`join.rs`), joins reports that are already read;
/// this one ends real processes, because the exit status of a process is what it is about.
#[tokio::test]
async fn a_shard_that_was_killed_or_crashed_says_how_it_ended_and_why_its_report_is_missing() {
    let (written, why) = after("killed", "kill -9 $$").await;
    let why = why.unwrap_or_default();
    assert_eq!(written, None);
    assert!(
        why.contains("signal: 9") && why.contains("No such file"),
        "{why}"
    );

    let (written, why) = after("cut", r#"printf '{"steps": [' > "$0"; exit 101"#).await;
    let why = why.unwrap_or_default();
    assert_eq!(written, None);
    assert!(
        why.contains("exit status: 101") && why.contains("EOF while parsing"),
        "{why}"
    );
}

/// The closest test is the one above; here the report is whole. Exit code 1 only says that a step failed, which the report says too.
#[tokio::test]
async fn a_shard_with_a_whole_report_is_only_mentioned_when_it_did_not_end_by_itself() {
    let write = r#"printf '{"steps": []}' > "$0"; "#;
    let whole = || Some(json!({"steps": []}));
    for (name, end) in [("passed", "exit 0"), ("failed", "exit 1")] {
        assert_eq!(after(name, &format!("{write}{end}")).await, (whole(), None));
    }
    let (written, why) = after("late", &format!("{write}kill -9 $$")).await;
    assert_eq!(written, whole());
    assert!(why.unwrap_or_default().contains("signal: 9"));
}
