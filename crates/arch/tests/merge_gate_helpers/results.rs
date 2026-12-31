//! A planted `mutants.out` folder: the result files and logs of a cargo-mutants run, without the run.

use super::write;
use std::path::Path;

/// The results cargo-mutants gives a mutant: the text file of each, and its name in `outcomes.json`.
const RESULTS: [(&str, &str); 4] = [
    ("caught", "CaughtMutant"),
    ("missed", "MissedMutant"),
    ("timeout", "Timeout"),
    ("unviable", "Unviable"),
];

/// The function a mutant's line names (`replace add -> i32 with 0`, `replace > with >= in is_big`).
fn function(line: &str) -> &str {
    let whole = line.split_once(": replace ").and_then(|(_, rest)| {
        let end = rest.find(" -> ")?;
        rest.get(..end)
    });
    whole.unwrap_or_else(|| line.rsplit(" in ").next().unwrap_or_default().trim())
}

/// The crate of the mutant `line` (`headla-core` for `crates/core/...`), as cargo names it.
fn package(line: &str) -> String {
    let folder = line.split('/').nth(1).unwrap_or_default();
    format!("headla-{folder}")
}

/// The log of a mutant of `package` as cargo-mutants writes it, when cargo said `did` (`Compiling`, `Fresh`) of the crate
/// in the build; in the test run after it, cargo calls every crate fresh.
pub fn build_log(package: &str, did: &str) -> String {
    let says = |did: &str| format!("{did:>12} {package} v0.1.0 (/planted/tree)\n");
    let (built, tested) = (says(did), says("Fresh"));
    format!(
        "\n*** mutation diff:\n*** cargo test --no-run --verbose\n{built}\n*** result: Success\n\n\
*** cargo test --verbose\n{tested}\n*** result: Success\n"
    )
}

/// One mutant as `outcomes.json` names it; its function starts at line `at`, and its log is the file `log`.
fn outcome(line: &str, result: &str, at: usize, log: &str) -> serde_json::Value {
    let file = line.split(':').next().unwrap_or_default();
    let span = serde_json::json!({ "start": { "line": at, "column": 1 } });
    let function = serde_json::json!({ "function_name": function(line), "span": span });
    let mutant = serde_json::json!({ "name": line, "package": package(line), "file": file, "function": function });
    serde_json::json!({ "scenario": { "Mutant": mutant }, "summary": result, "log_path": log })
}

/// Write `dir/mutants.out` with the `mutants` (result file, line of its text file, first line of its function), after the
/// run of the unchanged code; its path. The log of the first one of a result file is `log/<result file>-1.log`, and says that
/// its crate was compiled.
pub fn mutants_out(dir: &Path, mutants: &[(&str, &str, usize)]) -> String {
    let mut outcomes = vec![serde_json::json!({ "scenario": "Baseline", "summary": "Success" })];
    for (kind, name) in RESULTS {
        let of_kind = mutants.iter().filter(|(k, _, _)| *k == kind);
        let mut text = String::new();
        for (n, (_, line, at)) in of_kind.enumerate() {
            text += &format!("{line}\n");
            let log = format!("log/{kind}-{}.log", n + 1);
            let built = build_log(&package(line), "Compiling");
            write(dir, &[(&format!("mutants.out/{log}"), &built)]);
            outcomes.push(outcome(line, name, *at, &log));
        }
        write(dir, &[(&format!("mutants.out/{kind}.txt"), &text)]);
    }
    let all = serde_json::json!({ "total_mutants": mutants.len(), "outcomes": outcomes });
    write(dir, &[("mutants.out/outcomes.json", &all.to_string())]);
    dir.join("mutants.out").display().to_string()
}
