//! The self-test report: one entry per step, written as JSON with the time each step took, so
//! a slow step is visible (issue #107).

use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

/// One step of the report.
pub struct Step {
    pub name: String,
    pub passed: bool,
    pub detail: String,
    /// How long the step took, in milliseconds.
    pub ms: u64,
}

pub struct Report {
    pub steps: Vec<Step>,
    pub notes: Vec<String>,
    /// Steps not expected in this run.
    pub skipped: Vec<&'static str>,
    /// When the report was made: the run's wall-clock time ends at the write.
    born: Instant,
    /// When the last step was recorded: a step that is recorded when it ends took the time since.
    lap: Instant,
}

impl Default for Report {
    fn default() -> Report {
        let now = Instant::now();
        Report {
            steps: vec![],
            notes: vec![],
            skipped: vec![],
            born: now,
            lap: now,
        }
    }
}

/// How the note that names the slowest steps begins.
pub const SLOWEST_NOTE: &str = "slowest steps: ";

/// How many of the slowest steps the report names in its notes.
const SLOWEST: usize = 5;

impl Report {
    /// A report of a run that leaves the steps `skipped` out.
    pub fn without(skipped: Vec<&'static str>) -> Report {
        Report {
            skipped,
            ..Report::default()
        }
    }

    /// Is `step` one of this run (issue #1062: a shard runs a part of the steps)?
    pub fn wants(&self, step: &str) -> bool {
        !self.skipped.contains(&step)
    }

    /// Record a step that has just ended: it took the time since the previous step of this report
    /// ended (or since the report began). Steps that run side by side in one report, or are
    /// worked out together before they are recorded, use [`Report::record_timed`].
    pub fn record(&mut self, step: &str, passed: bool, detail: impl Into<String>) {
        let took = self.lap.elapsed();
        self.record_timed(step, passed, detail, took);
    }

    /// Record a step that collected its faults: it passes with the sentence `passed` when there are none, else it fails
    /// naming each fault (issue #530: the end of every step that only calls the API).
    pub fn record_fails(&mut self, step: &str, fails: &[String], passed: impl Into<String>) {
        let detail = if fails.is_empty() {
            passed.into()
        } else {
            fails.join("; ")
        };
        self.record(step, fails.is_empty(), detail);
    }

    /// Record a step with the time it took.
    pub fn record_timed(
        &mut self,
        step: &str,
        passed: bool,
        detail: impl Into<String>,
        took: Duration,
    ) {
        self.lap = Instant::now();
        let detail: String = detail.into();
        if crate::env::get("HEADLA_CHECK_TIMING").is_ok() {
            // A failure says why at once, so a long run that is cut short still tells.
            let why = if passed {
                String::new()
            } else {
                format!(" FAILED: {detail}")
            };
            eprintln!(
                "[{:>6.1}s] {step} ({} ms){why}",
                self.born.elapsed().as_secs_f32(),
                took.as_millis()
            );
        }
        self.steps.retain(|s| s.name != step);
        self.steps.push(Step {
            name: step.into(),
            passed,
            detail,
            ms: u64::try_from(took.as_millis()).unwrap_or(u64::MAX),
        });
    }

    /// The slowest steps, slowest first: (name, milliseconds).
    pub fn slowest(&self, n: usize) -> Vec<(String, u64)> {
        let mut all: Vec<(String, u64)> =
            self.steps.iter().map(|s| (s.name.clone(), s.ms)).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        all.truncate(n);
        all
    }

    /// Write the report; true when every expected step passed.
    pub fn write(&mut self, path: &Path) -> bool {
        for name in crate::steps::names()
            .iter()
            .filter(|s| !self.skipped.contains(s))
        {
            if !self.steps.iter().any(|s| s.name == *name) {
                self.steps.push(Step {
                    name: name.to_string(),
                    passed: false,
                    detail: "step did not run".into(),
                    ms: 0,
                });
            }
        }
        let slow: Vec<String> = self
            .slowest(SLOWEST)
            .iter()
            .map(|(name, ms)| format!("{name} {ms} ms"))
            .collect();
        self.notes
            .push(format!("{SLOWEST_NOTE}{}", slow.join(", ")));
        let steps: Vec<Value> = self
            .steps
            .iter()
            .map(|s| json!({"step": s.name, "passed": s.passed, "detail": s.detail, "ms": s.ms}))
            .collect();
        let total_ms = u64::try_from(self.born.elapsed().as_millis()).unwrap_or(u64::MAX);
        let doc = json!({"version": 1, "total_ms": total_ms, "steps": steps, "notes": self.notes});
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, serde_json::to_string_pretty(&doc).unwrap_or_default());
        self.steps.iter().all(|s| s.passed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_is_recorded_with_its_duration_and_the_slowest_are_named() {
        let mut r = Report::default();
        r.record_timed("login", true, "ok", Duration::from_millis(1200));
        r.record_timed("table", true, "ok", Duration::from_millis(300));
        r.record_timed(
            "axe-light",
            false,
            "1 violation",
            Duration::from_millis(9000),
        );
        r.record_timed("table", true, "again", Duration::from_millis(400));
        assert_eq!(
            r.steps.len(),
            3,
            "a step recorded again replaces the first record"
        );
        assert_eq!(
            r.slowest(2),
            vec![("axe-light".to_string(), 9000), ("login".to_string(), 1200)]
        );
        r.skipped = crate::steps::names();
        let file = std::env::temp_dir().join(format!("headla-report-{}.json", std::process::id()));
        assert!(!r.write(&file), "a failed step fails the report");
        let doc: Value = std::fs::read_to_string(&file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let _ = std::fs::remove_file(&file);
        let ms: Vec<(&str, u64)> = doc["steps"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|s| Some((s["step"].as_str()?, s["ms"].as_u64()?)))
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(
            ms,
            vec![("login", 1200), ("axe-light", 9000), ("table", 400)]
        );
        assert!(doc["total_ms"].is_u64());
        let note = doc["notes"][0].as_str().unwrap_or_default();
        assert_eq!(
            note,
            "slowest steps: axe-light 9000 ms, login 1200 ms, table 400 ms"
        );
    }

    #[test]
    fn a_step_recorded_when_it_ends_took_the_time_since_the_one_before() {
        let mut r = Report::default();
        std::thread::sleep(Duration::from_millis(30));
        r.record("first", true, "");
        r.record("second", true, "");
        let ms: Vec<u64> = r.steps.iter().map(|s| s.ms).collect();
        assert!(ms[0] >= 30, "{ms:?}");
        assert!(ms[1] < ms[0], "{ms:?}");
    }

    // The closest test is `a_step_recorded_when_it_ends_took_the_time_since_the_one_before`; it is about the time, so the
    // faults of an API step get a test of their own (issue #530).
    #[test]
    fn a_step_with_no_faults_passes_with_its_sentence_and_one_with_faults_fails_naming_each() {
        let mut r = Report::default();
        r.record_fails("clean", &[], "all went well");
        r.record_fails(
            "broken",
            &["one 500".into(), "two 403".into()],
            "all went well",
        );
        let seen: Vec<(&str, bool, &str)> = r
            .steps
            .iter()
            .map(|s| (s.name.as_str(), s.passed, s.detail.as_str()))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("clean", true, "all went well"),
                ("broken", false, "one 500; two 403")
            ]
        );
    }
}
