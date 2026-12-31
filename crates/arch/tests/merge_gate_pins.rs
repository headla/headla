//! `check-pins.sh` holds the tools of CI to one exact version (issues #521 and #9), run on a planted repository: it
//! refuses a tool that is not pinned exactly, a CI install at another version, a CI job that runs the merge gate or the
//! workspace tests without installing its tool, or a CI that never runs the gate.
//!
//! Moved from `merge_gate_paths.rs` (closest test file, which reads the real scripts and workflows of the gate): that
//! file was at the 300-line limit (issue #1233).

mod merge_gate_helpers;

use headla_arch::source_scan::root;
use merge_gate_helpers::{planted, run, write};
use std::fs;

/// Run check-pins.sh on a planted repository whose gate-tools.sh and CI hold `tools` and `ci`.
fn pins(name: &str, tools: &str, ci: &str) -> (i32, String) {
    pins_with(name, tools, ci, &[])
}

/// [`pins`] with more planted files (`extra`).
fn pins_with(name: &str, tools: &str, ci: &str, extra: &[(&str, &str)]) -> (i32, String) {
    let dir = planted(name, &[]);
    let script =
        fs::read_to_string(root().join(".github/scripts/check-pins.sh")).unwrap_or_default();
    assert!(!script.is_empty(), "check-pins.sh was not read");
    let mut files = vec![
        (".github/scripts/check-pins.sh", script.as_str()),
        (".github/scripts/gate-tools.sh", tools),
        (".github/workflows/ci.yml", ci),
    ];
    files.extend_from_slice(extra);
    write(&dir, &files);
    run(&dir, "sh", &[".github/scripts/check-pins.sh"], &[])
}

const EXACT: &str = "CARGO_MUTANTS_VERSION=\"=27.1.0\"\n";

/// A CI job `name` that runs `run`, with `install` as its tool line (empty: no install step).
fn ci_job(name: &str, install: &str, run: &str) -> String {
    let with = if install.is_empty() {
        String::new()
    } else {
        format!("      - with:\n          {install}\n")
    };
    format!("  {name}:\n    steps:\n{with}      - run: {run}\n")
}

#[test]
fn check_pins_refuses_a_gate_tool_without_an_exact_version_or_a_ci_install_at_another_one() {
    let exact = EXACT;
    let same = format!(
        "jobs:\n{}",
        ci_job(
            "gate",
            "tool: cargo-mutants@27.1.0",
            ".github/scripts/merge-gate.sh"
        )
    );
    let same = same.as_str();
    let (code, said) = pins("pins-ok", exact, same);
    assert_eq!(code, 0, "{said}");
    let (code, said) = pins("pins-loose", "CARGO_MUTANTS_VERSION=\"27\"\n", same);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("cargo-mutants is not pinned to an exact version"),
        "{said}"
    );
    // Another version, one that only matches when the dots are wildcards, and longer ones that start with the pin.
    for (name, version) in [
        ("pins-other", "27.0.0"),
        ("pins-dots", "27x1y0"),
        ("pins-longer", "27.1.01"),
        ("pins-suffix", "27.1.0-rc.1"),
    ] {
        let (code, said) = pins(name, exact, &same.replace("27.1.0", version));
        assert_eq!(code, 1, "{version}: {said}");
        let line = format!("tool: cargo-mutants@{version}\n");
        assert!(
            said.contains("CI installs cargo-mutants at another version") && said.contains(&line),
            "{version}: {said}"
        );
    }
}

#[test]
fn check_pins_refuses_a_ci_job_that_needs_the_gate_tool_without_installing_it() {
    let install = "tool: cargo-mutants@27.1.0";
    let gate = ci_job("gate", install, ".github/scripts/merge-gate.sh");
    let (code, said) = pins(
        "pins-none",
        EXACT,
        &format!("jobs:\n{}", ci_job("fmt", "", "cargo fmt --all --check")),
    );
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("no CI job runs the merge gate"), "{said}");
    for (job, run) in [
        ("test", "cargo test --workspace --locked"),
        ("coverage", "cargo llvm-cov --workspace --locked"),
        ("arch", "cargo test -p headla-arch --locked"),
    ] {
        let ci = format!("jobs:\n{gate}{}", ci_job(job, "", run));
        let (code, said) = pins(&format!("pins-{job}"), EXACT, &ci);
        assert_eq!(code, 1, "{said}");
        assert!(
            said.contains(&format!(
                "the CI job {job} runs the merge gate or its tests without `{install}`"
            )),
            "{said}"
        );
        let (code, said) = pins(
            &format!("pins-{job}-ok"),
            EXACT,
            &format!("jobs:\n{gate}{}", ci_job(job, install, run)),
        );
        assert_eq!(code, 0, "{said}");
    }
    let lint = format!(
        "jobs:\n{gate}{}",
        ci_job("clippy", "", "cargo clippy --workspace --all-targets")
    );
    let (code, said) = pins("pins-clippy", EXACT, &lint);
    assert_eq!(code, 0, "{said}");
}

/// Issue #9: cargo-about, the tool of the release's licence list, is pinned like the gate's tool, on the planted
/// repository of the two tests above with the licence script added.
#[test]
fn check_pins_refuses_a_licence_tool_without_an_exact_version_or_a_ci_install_at_another_one() {
    let gate = ci_job(
        "gate",
        "tool: cargo-mutants@27.1.0",
        ".github/scripts/merge-gate.sh",
    );
    let case = |name: &str, pin: &str, install: &str| {
        let ci = format!(
            "jobs:\n{gate}{}",
            ci_job("deny", install, "cargo deny check")
        );
        let script = format!("CARGO_ABOUT_VERSION=\"{pin}\"\n");
        let extra = [(".github/scripts/third-party-licenses.sh", script.as_str())];
        pins_with(name, EXACT, &ci, &extra)
    };
    let (code, said) = case("about-ok", "=0.9.3", "tool: cargo-deny,cargo-about@0.9.3");
    assert_eq!(code, 0, "{said}");
    let (code, said) = case("about-loose", "0.9", "tool: cargo-deny,cargo-about@0.9.3");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("cargo-about is not pinned to an exact version"),
        "{said}"
    );
    let (code, said) = case(
        "about-other",
        "=0.9.3",
        "tool: cargo-deny,cargo-about@0.9.4",
    );
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains(
            "CI installs cargo-about at another version than third-party-licenses.sh (0.9.3)"
        ),
        "{said}"
    );
    assert!(
        said.contains("no CI job installs cargo-about@0.9.3"),
        "{said}"
    );
    let (code, said) = case("about-none", "=0.9.3", "tool: cargo-deny");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("no CI job installs cargo-about@0.9.3"),
        "{said}"
    );
}
