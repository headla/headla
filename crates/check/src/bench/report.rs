//! What a run prints and writes: the table (value, unit, budget, verdict) and a JSON file with the same rows and what it takes to
//! repeat the run (the machine, the size of the data, the number of clients and how long they sent requests).

use super::budget::{Line, Verdict};
use serde_json::{json, Value};
use std::process::Command;

/// How the run was set up.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub posts: u64,
    pub workers: usize,
    pub seconds: f64,
    /// A release build of the server (the numbers of a debug build are not comparable).
    pub release: bool,
}

/// The first line of what a command prints, or "unknown".
fn said(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

/// The machine: operating system, processor, cores and memory.
pub fn machine() -> Value {
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    let (cpu, ram) = if cfg!(target_os = "macos") {
        let bytes: f64 = said("sysctl", &["-n", "hw.memsize"]).parse().unwrap_or(0.0);
        (
            said("sysctl", &["-n", "machdep.cpu.brand_string"]),
            format!("{:.0} GB", bytes / 1e9),
        )
    } else {
        let cpu = said(
            "sh",
            &["-c", "grep -m1 'model name' /proc/cpuinfo | cut -d: -f2"],
        );
        let kb: f64 = said(
            "sh",
            &["-c", "grep -m1 MemTotal /proc/meminfo | tr -dc 0-9"],
        )
        .parse()
        .unwrap_or(0.0);
        (cpu, format!("{:.0} GB", kb / 1e6))
    };
    json!({"os": said("uname", &["-sr"]), "cpu": cpu, "cores": cores, "memory": ram})
}

/// One number as the table shows it.
fn shown(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// The words of a verdict.
fn word(v: &Verdict) -> String {
    match v {
        Verdict::Within => "ok".into(),
        Verdict::Close(p) => format!("ok, {p:.1} % over (inside the 10 % margin)"),
        Verdict::Over(p) => format!("FAILS: {p:.1} % over"),
        Verdict::Free => "no budget".into(),
        Verdict::NotMeasured => "FAILS: budget for a number that was not measured".into(),
    }
}

/// The table, as text.
pub fn table(lines: &[Line]) -> String {
    let width = lines
        .iter()
        .map(|l| l.label.chars().count())
        .max()
        .unwrap_or(10);
    let mut out = format!(
        "{:<width$}  {:>10}  {:<6}  {:>9}  verdict\n",
        "metric", "value", "unit", "budget"
    );
    for l in lines {
        out.push_str(&format!(
            "{:<width$}  {:>10}  {:<6}  {:>9}  {}\n",
            l.label,
            l.value.map_or("-".into(), shown),
            l.unit,
            l.budget.map_or("-".into(), shown),
            word(&l.verdict)
        ));
    }
    out
}

/// The JSON of a run.
pub fn json_of(setup: &Setup, lines: &[Line], notes: &[String]) -> Value {
    let rows: Vec<Value> = lines
        .iter()
        .map(|l| {
            json!({"id": l.id, "label": l.label, "unit": l.unit, "value": l.value, "budget": l.budget,
                   "verdict": word(&l.verdict)})
        })
        .collect();
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "machine": machine(),
        "setup": {"items": setup.posts, "clients": setup.workers, "seconds_per_scenario": setup.seconds, "release_build": setup.release},
        "notes": notes,
        "results": rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(label: &str, value: Option<f64>, budget: Option<f64>, verdict: Verdict) -> Line {
        Line {
            id: label.into(),
            label: label.into(),
            unit: "ms",
            value,
            budget,
            verdict,
        }
    }

    #[test]
    fn the_table_has_a_row_for_every_line_with_its_verdict_in_words() {
        let t = table(&[
            line("List p95", Some(41.234), Some(50.0), Verdict::Within),
            line("Search p95", Some(210.0), Some(100.0), Verdict::Over(110.0)),
            line("Free", Some(3.0), None, Verdict::Free),
            line("Gone", None, Some(5.0), Verdict::NotMeasured),
        ]);
        let rows: Vec<&str> = t.lines().collect();
        assert_eq!(rows.len(), 5);
        assert!(
            rows[0].starts_with("metric")
                && rows[0].contains("budget")
                && rows[0].contains("verdict")
        );
        assert!(rows[1].contains("41.2") && rows[1].contains("ok"));
        assert!(rows[2].contains("FAILS: 110.0 % over"));
        assert!(rows[3].contains("no budget") && rows[3].contains(" - "));
        assert!(rows[4].contains("FAILS") && rows[4].contains("not measured"));
    }

    #[test]
    fn numbers_are_shown_with_the_digits_that_matter() {
        assert_eq!(
            (
                shown(1234.5).as_str(),
                shown(41.234).as_str(),
                shown(0.5).as_str()
            ),
            ("1234", "41.2", "0.50")
        );
    }

    #[test]
    fn the_json_carries_the_setup_the_rows_and_the_machine() {
        let setup = Setup {
            posts: 100_000,
            workers: 8,
            seconds: 5.0,
            release: true,
        };
        let v = json_of(
            &setup,
            &[line("A", Some(1.0), Some(2.0), Verdict::Within)],
            &["no browser".into()],
        );
        assert_eq!(v["setup"]["items"], 100_000);
        assert_eq!(v["results"][0]["id"], "A");
        assert_eq!(v["notes"][0], "no browser");
        assert!(v["machine"]["cores"].as_u64().is_some_and(|c| c > 0));
    }
}
