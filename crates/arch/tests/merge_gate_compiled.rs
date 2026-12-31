//! A mutant whose own crate was not compiled is no result (issue #1233): cargo took a build it had, so the tests ran on the
//! unchanged code. The gate reads the log of each mutant, names such a one as "not compiled", fails, and counts it neither
//! as caught nor as survived.
//!
//! Closest test: `a_run_that_met_a_full_disk_fails_the_gate` in `merge_gate_verdicts.rs`, which reads the logs too. It cannot
//! be extended: its logs belong to no mutant, and that file is near the 300-line limit.

mod merge_gate_helpers;

use merge_gate_helpers::{build_log, gate, mutants_out, scratch, write};
use std::fs;
use std::path::Path;

const CAUGHT: &str = "crates/wire/src/sum.rs:4:5: replace add -> i32 with 0";
const MISSED: &str = "crates/wire/src/sum.rs:9:7: replace > with >= in is_big";
const TIMEOUT: &str = "crates/wire/src/sum.rs:14:9: replace -= with += in count_down";

/// A planted run with a mutant of each of three results, all of `headla-wire`, whose logs say that it was compiled.
fn run_of_three(dir: &Path) -> String {
    let all = [
        ("caught", CAUGHT, 3),
        ("missed", MISSED, 8),
        ("timeout", TIMEOUT, 12),
    ];
    mutants_out(dir, &all)
}

/// Put `log` in place of the log of the only mutant of the result file `kind`.
fn relog(dir: &Path, kind: &str, log: &str) {
    write(dir, &[(&format!("mutants.out/log/{kind}-1.log"), log)]);
}

fn not_compiled(mutant: &str) -> String {
    format!("not compiled (its tests ran on the unchanged code): {mutant} (no `Compiling headla-wire` in the build of its log")
}

#[test]
fn a_mutant_whose_crate_is_only_fresh_is_named_and_counts_neither_as_caught_nor_as_survived() {
    let dir = scratch("fresh");
    let out = run_of_three(&dir);
    let (code, said) = gate(&["mutants-verdict", &out]);
    assert_eq!(code, 1, "{said}");
    let counts = "3 mutants tried, 1 caught, 0 unviable, 1 timed out, 1 survived";
    assert!(said.contains(counts), "{said}");
    assert!(
        !said.contains("not compiled (")
            && said.contains(", 0 without a result (crate not compiled)"),
        "{said}"
    );
    for kind in ["caught", "missed", "timeout"] {
        relog(&dir, kind, &build_log("headla-wire", "Fresh"));
    }
    let (code, said) = gate(&["mutants-verdict", &out]);
    assert_eq!(code, 1, "{said}");
    let counts = "3 mutants tried, 0 caught, 0 unviable, 0 timed out, 0 survived (0 listed as equivalent), 3 without a result";
    assert!(said.contains(counts), "{said}");
    for mutant in [CAUGHT, MISSED, TIMEOUT] {
        assert!(said.contains(&not_compiled(mutant)), "{mutant}: {said}");
    }
    let judged = said.contains("survived (no test") || said.contains("timed out (no test");
    assert!(!judged, "{said}");
}

#[test]
fn a_caught_mutant_fails_the_gate_unless_the_build_of_its_log_compiled_its_own_crate() {
    let dir = scratch("own-crate");
    let out = mutants_out(&dir, &[("caught", CAUGHT, 3)]);
    let (code, said) = gate(&["mutants-verdict", &out]);
    assert_eq!(code, 0, "{said}");
    // With colours, as in the workflows (issue #2050): the codes stand before and after the word.
    let coloured = |did| {
        let word = format!("\u{1b}[1m\u{1b}[92m{did:>12}\u{1b}[0m headla-wire");
        build_log("headla-wire", did).replace(&format!("{did:>12} headla-wire"), &word)
    };
    relog(&dir, "caught", &coloured("Compiling"));
    let (code, said) = gate(&["mutants-verdict", &out]);
    assert_eq!(code, 0, "{said}");
    let fresh = build_log("headla-wire", "Fresh");
    for (why, log) in [
        ("another crate", build_log("headla-wires", "Compiling")),
        (
            "a part of the name",
            build_log("headla-wire-x", "Compiling"),
        ),
        // A test that builds a crate of that name prints the line after the build of the mutant.
        (
            "the test run",
            format!("{fresh}   Compiling headla-wire v0.1.0 (/elsewhere)\n"),
        ),
        // The diff of the mutant stands before the build in its log.
        (
            "the diff",
            format!("+//! Compiling headla-wire v1\n{fresh}"),
        ),
        ("nothing", String::new()),
        ("fresh, with colours", coloured("Fresh")),
    ] {
        relog(&dir, "caught", &log);
        let (code, said) = gate(&["mutants-verdict", &out]);
        assert_eq!(code, 1, "{why}: {said}");
        assert!(said.contains(&not_compiled(CAUGHT)), "{why}: {said}");
        assert!(said.contains("1 mutants tried, 0 caught"), "{why}: {said}");
    }
    // Without its log nobody can tell, so it is no result either.
    assert!(fs::remove_file(dir.join("mutants.out/log/caught-1.log")).is_ok());
    let (code, said) = gate(&["mutants-verdict", &out]);
    assert!(code == 1 && said.contains(&not_compiled(CAUGHT)), "{said}");
}
