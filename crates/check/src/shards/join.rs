//! The reports of the shards joined into the one report of the run, in the format it always had (issue #1062).

use crate::report::{Report, Step, SLOWEST_NOTE};
use serde_json::Value;

/// Add what the shard with the steps `own` wrote (`None`: it wrote nothing) to the report of the run. A registered step counts only
/// from the shard it was given to; a step that a shard was given and did not report is a failed one, with the reason.
pub fn join(report: &mut Report, k: usize, own: &[&'static str], written: Option<&Value>) {
    let registered = crate::steps::names();
    let steps = written.and_then(|doc| doc["steps"].as_array());
    let mut took = 0;
    for step in steps.into_iter().flatten() {
        let name = step["step"].as_str().unwrap_or_default();
        if registered.contains(&name) && !own.contains(&name) {
            continue;
        }
        let ms = step["ms"].as_u64().unwrap_or_default();
        took += ms;
        report.steps.push(Step {
            name: name.into(),
            passed: step["passed"] == true,
            detail: step["detail"].as_str().unwrap_or_default().into(),
            ms,
        });
    }
    for name in own {
        if !report.steps.iter().any(|s| s.name == *name) {
            report.steps.push(Step {
                name: (*name).into(),
                passed: false,
                detail: format!("shard {k} ended without a result for this step"),
                ms: 0,
            });
        }
    }
    for note in written
        .and_then(|doc| doc["notes"].as_array())
        .into_iter()
        .flatten()
    {
        let note = note.as_str().unwrap_or_default().to_string();
        if !note.starts_with(SLOWEST_NOTE) && !report.notes.contains(&note) {
            report.notes.push(note);
        }
    }
    let total = written
        .and_then(|doc| doc["total_ms"].as_u64())
        .unwrap_or_default();
    report.notes.push(format!(
        "shard {k}: {} steps, {} s of steps in {} s",
        own.len(),
        took / 1000,
        total / 1000
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn seen(r: &Report) -> Vec<(&str, bool, &str, u64)> {
        r.steps
            .iter()
            .map(|s| (s.name.as_str(), s.passed, s.detail.as_str(), s.ms))
            .collect()
    }

    #[test]
    fn a_step_counts_once_from_its_own_shard_and_what_a_step_adds_itself_is_kept() {
        let mut r = Report::default();
        let first = json!({"version": 1, "total_ms": 9000, "steps": [
            {"step": "login", "passed": true, "detail": "ok", "ms": 1500},
            {"step": "table", "passed": false, "detail": "not mine", "ms": 1}],
            "notes": ["signed in through the login page", "slowest steps: login 1500 ms"]});
        let second = json!({"version": 1, "total_ms": 4000, "steps": [
            {"step": "table", "passed": true, "detail": "sorted", "ms": 3000},
            {"step": "a_part_of_a_step", "passed": true, "detail": "", "ms": 0}],
            "notes": ["signed in through the login page"]});
        join(&mut r, 0, &["login"], Some(&first));
        join(&mut r, 1, &["table"], Some(&second));
        assert_eq!(
            seen(&r),
            [
                ("login", true, "ok", 1500),
                ("table", true, "sorted", 3000),
                ("a_part_of_a_step", true, "", 0)
            ]
        );
        assert_eq!(
            r.notes,
            [
                "signed in through the login page",
                "shard 0: 1 steps, 1 s of steps in 9 s",
                "shard 1: 1 steps, 3 s of steps in 4 s"
            ]
        );
    }

    #[test]
    fn a_shard_that_wrote_no_report_or_left_a_step_out_fails_those_steps() {
        let mut r = Report::default();
        join(&mut r, 2, &["login", "table"], None);
        let doc = json!({"steps": [{"step": "user", "passed": true, "detail": "", "ms": 1}]});
        join(&mut r, 3, &["user", "icons"], Some(&doc));
        let why = |k: u32| format!("shard {k} ended without a result for this step");
        assert_eq!(
            seen(&r),
            [
                ("login", false, why(2).as_str(), 0),
                ("table", false, why(2).as_str(), 0),
                ("user", true, "", 1),
                ("icons", false, why(3).as_str(), 0)
            ]
        );
    }
}
