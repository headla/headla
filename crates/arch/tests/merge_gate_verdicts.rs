//! The verdicts of the merge gate's mutation testing (`.github/scripts/merge_gate.py`, issue #521) on
//! planted cargo-mutants result files: a surviving or a timed-out mutant fails with its file, line, column and change
//! unless `.github/mutants-equivalent.txt` lists it with a reason, and an entry without a reason or without its
//! file, line and change is refused (issue #1233); a result line the gate cannot read, a count that differs from `outcomes.json`,
//! or a listed line that matches more than one mutant fails the gate; `pr-body` puts the figures into a pull request text once, and
//! `require-figures` stops a merge whose text lacks them or holds a broken block (half a block, or the end
//! marker before the start). A run whose build logs say the disk was full is no proof (issue #1063).
//!
//! Closest test: `gate_script.rs` (runs `gate.py` on planted files the same way). It cannot be extended: it
//! holds another script, the size and migration gate, and its command line has no mutants.

mod merge_gate_helpers;

use merge_gate_helpers::{gate, scratch, write, Scratch};
use std::fs;
use std::path::Path;

const MISSED: &str = "crates/core/src/sum.rs:9:7: replace > with >= in is_big";
const TIMEOUT: &str = "crates/core/src/sum.rs:14:9: replace -= with += in count_down";

/// A `mutants.out` folder as cargo-mutants writes it: one caught, one unviable, and the given missed and
/// timed-out mutants; `outcomes.json` counts every line.
fn mutants_out(dir: &Path, missed: &str, timeout: &str) -> String {
    let caught = "crates/core/src/sum.rs:4:5: replace add -> i32 with 0";
    let unviable = "crates/core/src/sum.rs:4:5: replace add -> i32 with Default::default()";
    let mut all = vec![("caught", caught, 3), ("unviable", unviable, 3)];
    all.extend(missed.lines().map(|line| ("missed", line, 8)));
    all.extend(timeout.lines().map(|line| ("timeout", line, 12)));
    merge_gate_helpers::mutants_out(dir, &all)
}

/// The verdict on `out` with `listed` as the reviewed list of equivalent mutants.
fn verdict(dir: &Path, out: &str, listed: &str) -> (i32, String) {
    write(dir, &[("equivalent.txt", listed)]);
    let listed = dir.join("equivalent.txt").display().to_string();
    gate(&["mutants-verdict", out, "--equivalent", &listed])
}

#[test]
fn a_surviving_mutant_fails_with_its_file_line_column_and_change() {
    let dir = scratch("missed");
    let out = mutants_out(&dir, &format!("{MISSED}\n"), "");
    let (code, said) = verdict(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    let line = format!("survived (no test failed): {MISSED}\n");
    assert!(said.contains(&line), "{said}");
    let counts = "3 mutants tried, 1 caught, 1 unviable, 0 timed out, 1 survived";
    assert!(said.contains(counts), "{said}");
}

#[test]
fn a_timed_out_mutant_fails_unless_it_is_listed() {
    let dir = scratch("timeout");
    let out = mutants_out(&dir, "", &format!("{TIMEOUT}\n"));
    let (code, said) = verdict(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    let line = format!("timed out (no test finished): {TIMEOUT}\n");
    assert!(said.contains(&line), "{said}");
    assert!(said.contains("1 timed out, 0 survived"), "{said}");
    let listed = "crates/core/src/sum.rs:14: replace -= with += in count_down # the loop never ends; a test cannot wait for it\n";
    let (code, said) = verdict(&dir, &out, listed);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("(1 listed as equivalent)"), "{said}");
}

#[test]
fn a_mutant_listed_as_equivalent_with_a_reason_passes_and_without_one_is_refused() {
    let dir = scratch("equivalent");
    let out = mutants_out(&dir, &format!("{MISSED}\n"), "");
    let entry = "crates/core/src/sum.rs:9: replace > with >= in is_big";
    let listed =
        format!("# reviewed\n{entry} # both sides meet only at 0, where the answer is the same\n");
    let (code, said) = verdict(&dir, &out, &listed);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("(1 listed as equivalent)"), "{said}");
    let (code, said) = verdict(&dir, &out, &format!("{entry}\n"));
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("equivalent.txt:1 has no reason"), "{said}");
    let no_file = "crates/core/src/sum.rs replace > with >= in is_big # a reason, but no `: `\n";
    let (code, said) = verdict(&dir, &out, no_file);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("equivalent.txt:1 does not name the file and the change"),
        "{said}"
    );
    assert!(!said.contains("has no reason"), "{said}");
}

#[test]
fn a_result_line_the_gate_cannot_read_or_a_count_that_differs_from_outcomes_json_fails() {
    let dir = scratch("unreadable");
    let colon = "crates/core/src/a:b.rs:3:1: replace f -> bool with true";
    let odd = "crates/core/src/sum.rs replace > with >= in is_big";
    let out = mutants_out(&dir, &format!("{colon}\n{odd}\n"), "");
    let (code, said) = verdict(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains(
            "survived (no test failed): crates/core/src/a:b.rs:3:1: replace f -> bool with true"
        ),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "missed.txt:2 is not a mutant the gate can read: {odd}"
        )),
        "{said}"
    );
    let out = mutants_out(&dir, "", "");
    write(
        &dir,
        &[("mutants.out/outcomes.json", "{\"total_mutants\": 5}")],
    );
    let (code, said) = verdict(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("outcomes.json counts 5 mutants, but the result files name 2"),
        "{said}"
    );
    write(&dir, &[("mutants.out/outcomes.json", "{}")]);
    let (code, said) = verdict(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("outcomes.json gives no total_mutants"),
        "{said}"
    );
}

/// The verdict on `out` with one entry of the equivalent list: the change of [`MISSED`] at `place`, with a reason.
fn excused_at(dir: &Path, out: &str, place: &str) -> (i32, String) {
    let change = "replace > with >= in is_big # both sides meet only at 0";
    verdict(
        dir,
        out,
        &format!("crates/core/src/sum.rs{place}: {change}\n"),
    )
}

#[test]
fn an_entry_excuses_one_mutant_only_and_two_on_one_line_differ_by_their_column() {
    let dir = scratch("same-text");
    let second = "crates/core/src/sum.rs:9:20: replace > with >= in is_big";
    let out = mutants_out(&dir, &format!("{MISSED}\n{second}\n"), "");
    let (code, said) = excused_at(&dir, &out, ":9");
    assert_eq!(code, 1, "{said}");
    let both = "equivalent.txt:1 matches 2 mutants (at 9:7, 9:20); name the one it excuses";
    assert!(said.contains(both), "{said}");
    assert!(said.contains("(0 listed as equivalent)"), "{said}");
    for survivor in [MISSED, second] {
        let line = format!("survived (no test failed): {survivor}\n");
        assert!(said.contains(&line), "{survivor}: {said}");
    }
    let (code, said) = excused_at(&dir, &out, ":9:7");
    assert_eq!(code, 1, "{said}");
    let excused = format!("listed as equivalent: {MISSED}\n");
    assert!(said.contains(&excused), "{said}");
    let left = format!("survived (no test failed): {second}\n");
    assert!(said.contains(&left), "{said}");
    assert_eq!(said.matches("survived (no test failed)").count(), 1);
}

#[test]
fn an_entry_without_a_line_is_refused_and_excuses_nothing() {
    let dir = scratch("no-line");
    let out = mutants_out(&dir, &format!("{MISSED}\n"), "");
    let (code, said) = excused_at(&dir, &out, "");
    assert_eq!(code, 1, "{said}");
    let why = "equivalent.txt:1 names no line (write `<file>:<line>: <change> # <reason>`)";
    assert!(said.contains(why), "{said}");
    let left = format!("survived (no test failed): {MISSED}\n");
    assert!(said.contains(&left), "{said}");
    // The entry is refused also when no mutant of the run is the one it names.
    let out = mutants_out(&dir, "", "");
    let (code, said) = excused_at(&dir, &out, "");
    assert!(code == 1 && said.contains(why), "{said}");
}

#[test]
fn a_run_without_results_is_no_verdict() {
    let dir = scratch("no-results");
    let (code, said) = verdict(&dir, &dir.join("missing").display().to_string(), "");
    assert_eq!(code, 2, "{said}");
    assert!(said.contains("wrote no results"), "{said}");
    assert!(!said.contains("Traceback"), "{said}");
}

/// A gate output folder holding only the report `text`, and a pull request text `body`; (the scratch folder
/// to keep while the test runs, the output folder, the body file).
fn report_and_body(name: &str, text: &str, body: &str) -> (Scratch, String, String) {
    let dir = scratch(name);
    write(&dir, &[("out/report.md", text), ("body.md", body)]);
    let (out, file) = (dir.join("out"), dir.join("body.md"));
    (dir, out.display().to_string(), file.display().to_string())
}

// A line of every stage, as `require-figures` needs: mutation testing and the baselines of issue #629.
const REPORT: &str = "## Merge gate: are the tests proven?\n\n- **passed** Mutation testing: no product Rust code changed.\n- **passed** Baselines: 4 files compared with the merge base, none grew.\n";
const START: &str = "<!-- merge-gate figures -->";
const END: &str = "<!-- end of merge-gate figures -->";

#[test]
fn the_figures_go_into_the_pull_request_text_once_and_a_text_without_them_is_stopped() {
    let (_dir, out, body) = report_and_body("pr-body", REPORT, "Implements #1.\n");
    assert_eq!(gate(&["require-figures", &body]).0, 1);
    for _ in 0..2 {
        let (code, said) = gate(&["pr-body", &out, &body]);
        assert_eq!(code, 0, "{said}");
    }
    let text = fs::read_to_string(&body).unwrap_or_default();
    assert!(text.starts_with("Implements #1.\n"), "{text}");
    assert_eq!(text.matches(START).count(), 1, "{text}");
    assert!(text.contains("Mutation testing: no product"), "{text}");
    let (code, said) = gate(&["require-figures", &body]);
    assert_eq!(code, 0, "{said}");
    // Figures without the baselines line (a report of an older gate) are stopped, naming the missing stage.
    let older = REPORT.replace(
        "- **passed** Baselines: 4 files compared with the merge base, none grew.\n",
        "",
    );
    let (_dir, out, body) = report_and_body("pr-body-older", &older, "Implements #1.\n");
    assert_eq!(gate(&["pr-body", &out, &body]).0, 0);
    let (code, said) = gate(&["require-figures", &body]);
    assert!(code == 1 && said.contains("missing: Baselines"), "{said}");
}

/// The pull request text `text` is refused by `require-figures` and by `pr-body`, which says `why`; its scratch folder and
/// the path of the text in it.
fn refused_by_both(name: &str, text: &str, why: &str) -> (Scratch, String) {
    let (dir, out, body) = report_and_body(name, REPORT, text);
    let (code, said) = gate(&["require-figures", &body]);
    assert_eq!(code, 1, "{said}");
    let (code, said) = gate(&["pr-body", &out, &body]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains(why), "{said}");
    (dir, body)
}

#[test]
fn a_text_with_half_or_a_reversed_figures_block_is_refused_and_no_report_stops_the_merge() {
    let half = format!("Implements #1.\n\n{START}\n- **passed** Mutation testing: old figures\n");
    let _half = refused_by_both("half-block", &half, "only one of the two figures markers");
    let reversed = format!("Implements #1.\n\n{END}\n{REPORT}{START}\n");
    let (_reversed, body) =
        refused_by_both("reversed", &reversed, "the end marker before the start");
    let text = fs::read_to_string(&body).unwrap_or_default();
    assert_eq!(text, reversed, "a refused text was changed");
    let (_missing, missing, body) = report_and_body("no-report", "", "Implements #1.\n");
    let _ = fs::remove_file(Path::new(&missing).join("report.md"));
    let (code, said) = gate(&["pr-body", &missing, &body]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("no merge gate report"), "{said}");
}

// Closest test: `a_result_line_the_gate_cannot_read_or_a_count_that_differs_from_outcomes_json_fails`. It is not
// extended: its planted results are refused for their text, while these are whole and only a build log speaks.
#[test]
fn a_run_that_met_a_full_disk_fails_the_gate() {
    let dir = scratch("full-disk");
    // In two parts, so a build log that shows this line is not taken for a full disk.
    let log = concat!(
        "error: failed to write: No space left ",
        "on device (os error 28)\n"
    );
    let out = mutants_out(&dir, "", "");
    let mismatch = "error[E0308]: mismatched types\n";
    write(&dir, &[("mutants.out/log/a.log", mismatch)]);
    let (code, said) = gate(&["mutants-verdict", &out]);
    assert_eq!(code, 0, "{said}");
    write(&dir, &[("mutants.out/log/b.log", log)]);
    let (code, said) = gate(&["mutants-verdict", &out]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("b.log: the disk was full"), "{said}");
}
