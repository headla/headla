//! Where the merge gate's mutation testing runs (issue #521): `merge-gate.sh` clears the last run's figures,
//! installs the pinned tool and then runs the gate (the local pre-merge check runs this script on every merge);
//! CI installs the same pinned cargo-mutants for the tests that need it and runs the script in a job of its
//! own; and every test function of the gate's tests stays under 50 lines. That `check-pins.sh` refuses another
//! version of the tool is in `merge_gate_pins.rs`.
//!
//! Closest test: `repository.rs` (reads the workflow files). It cannot be extended: it is at 248 of its 300
//! lines, and it holds no rule about the merge gate.

mod long_functions;

use headla_arch::source_scan::root;
use long_functions::long_tests;
use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Where `needle` first stands in `text`; fails naming the missing text.
fn place(text: &str, needle: &str, file: &str) -> usize {
    let found = text.find(needle);
    assert!(found.is_some(), "{file} does not hold `{needle}`");
    found.unwrap_or_default()
}

#[test]
fn the_merge_gate_script_clears_old_figures_then_installs_the_tool_then_runs_the_gate() {
    let file = ".github/scripts/merge-gate.sh";
    let script = read(file);
    let clear = place(&script, "rm -rf shots/merge-gate", file);
    let tools = place(&script, "sh .github/scripts/gate-tools.sh", file);
    let gate = place(&script, "merge_gate.py all", file);
    assert!(
        clear < tools && tools < gate,
        "{file} runs its steps out of order"
    );
}

/// The pinned version of cargo-mutants in gate-tools.sh.
fn pinned() -> String {
    let tools = read(".github/scripts/gate-tools.sh");
    let line = tools
        .lines()
        .find(|l| l.starts_with("CARGO_MUTANTS_VERSION=\"="));
    let version = line.map(|l| {
        l.trim_start_matches("CARGO_MUTANTS_VERSION=\"=")
            .trim_end_matches('"')
    });
    let version = version.unwrap_or_default().to_string();
    assert!(!version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.'));
    version
}

/// The text of the CI job `name` (from its key line to the next job).
fn job(ci: &str, name: &str) -> String {
    let key = format!("\n  {name}:\n");
    let rest = &ci[place(ci, &key, "ci.yml") + key.len()..];
    let block = rest
        .lines()
        .take_while(|l| l.is_empty() || l.starts_with("    "));
    block.map(|l| format!("{l}\n")).collect()
}

#[test]
fn ci_installs_the_pinned_tool_where_tests_need_it_and_runs_the_gate_in_a_job_of_its_own() {
    let (ci, install) = (
        read(".github/workflows/ci.yml"),
        format!("tool: cargo-mutants@{}", pinned()),
    );
    for name in ["architecture", "test", "coverage", "merge-gate"] {
        let block = job(&ci, name);
        assert!(
            block.contains(&install),
            "the CI job {name} does not install `{install}`"
        );
    }
    let gate = job(&ci, "merge-gate");
    // The job and its step carry the name of both stages (issue #725).
    let named = "name: Merge gate (mutation testing and baselines)";
    assert_eq!(gate.matches(named).count(), 2, "{gate}");
    assert!(
        gate.contains("run: .github/scripts/merge-gate.sh"),
        "{gate}"
    );
    assert!(
        gate.contains("fetch-depth: 0"),
        "the gate needs the base branch: {gate}"
    );
    let rules = read(".github/rulesets/main.json");
    assert!(
        rules.contains("\"Merge gate (mutation testing and baselines)\""),
        "the ruleset does not require the gate"
    );
    // The old name stays required and reports the gate's own result until the live ruleset asks for the new
    // one (issue #775): a skipped required check counts as passed, so the job always runs and fails on anything
    // but the gate's success.
    let old = job(&ci, "merge-gate-old-name");
    for need in [
        "name: Merge gate (mutation testing)\n",
        "needs: merge-gate\n",
        "if: always() && github.event_name == 'pull_request'\n",
        "\"${{ needs.merge-gate.result }}\" = success",
    ] {
        assert!(old.contains(need), "the old-name job lacks `{need}`: {old}");
    }
    assert!(
        rules.contains("\"Merge gate (mutation testing)\""),
        "{rules}"
    );
}

#[test]
fn every_test_function_of_the_merge_gate_stays_under_50_lines() {
    let planted_long = format!(
        "#[test]\nfn long() {{\n{}}}\n",
        "    let _ = 1;\n".repeat(48)
    );
    assert_eq!(long_tests(&planted_long), vec![("long".to_string(), 50)]);
    let planted_async = format!("async fn slow() {{\n{}}}\n", "    let _ = 1;\n".repeat(49));
    assert_eq!(long_tests(&planted_async), vec![("slow".to_string(), 51)]);
    let entries = fs::read_dir(root().join("crates/arch/tests"))
        .into_iter()
        .flatten();
    let gate_files: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("merge_gate_"))
        })
        .collect();
    assert!(
        gate_files.len() >= 3,
        "the merge gate's tests were not found"
    );
    for path in gate_files {
        let text = fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(long_tests(&text), vec![], "{}", path.display());
    }
}
