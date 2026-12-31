//! The reviewed list of equivalent mutants that the merge gate really reads (`.github/mutants-equivalent.txt`)
//! excuses none of the seven token reader mutants that the watchdog test catches (issue #619). The watchdog test
//! (`a_bounded_time_is_enough_to_read_every_kind_of_token` in `crates/arch/src/duplication/tokens_tests.rs`)
//! turns a reader that loops forever into a failed run, so these mutants are caught, not equivalent. The test
//! matches each mutant by its name (line, change and function), not by the words of its reason (issue #725), and
//! finds each line by its function and text (issue #775), so an edit to `tokens.rs` moves the numbers with it.
//! The rule that no line excuses a mutant because a feature is off is in `merge_gate_equivalent_features.rs`.
//!
//! Moved from `merge_gate_verdicts.rs` (closest test file, with
//! `a_mutant_listed_as_equivalent_with_a_reason_passes_and_without_one_is_refused`): that file is near the
//! 300-line limit, and its tests check planted lists, while this rule is about the list the gate really reads.

mod equivalent_list_common;

use equivalent_list_common::parse_entry;
use std::fs;

const TOKENS: &str = "crates/arch/src/duplication/tokens.rs";

/// The seven mutants the watchdog catches: (function, change, text that only the mutated line of that function
/// holds). Their line numbers are found in `tokens.rs` by [`lines_in`] (issue #775), so an edit above them moves
/// the numbers here too.
const CAUGHT: [(&str, &str, &str); 7] = [
    ("run", "+= with *=", "end += 1;"),
    ("block_comment_end", "+= with *=", "end += 1;"),
    ("block_comment_end", "+= with -=", "end += 1;"),
    ("quoted_end", "+= with *=", "end += if"),
    ("regex_end", "+= with -=", "=> end += 1,"),
    ("regex_end", "+= with *=", "end += 1;"),
    ("raw_end", "+= with *=", "end += 1;"),
];

/// The 1-based line of each of [`CAUGHT`] in `source` (0 when its function or text is missing), with its change
/// and function: the line of the function's body (from `fn <name>(` to the closing `}` at the start of a line)
/// that holds the text and the change's operator.
fn lines_in(source: &str) -> Vec<(usize, &'static str, &'static str)> {
    let lines: Vec<&str> = source.lines().collect();
    CAUGHT
        .iter()
        .map(|&(function, change, text)| {
            let operator = change.split(' ').next().unwrap_or_default();
            let start = lines
                .iter()
                .position(|l| l.starts_with(&format!("fn {function}(")));
            let body = start.map_or(&[][..], |s| body_of(&lines, s));
            let at = body
                .iter()
                .position(|l| l.contains(text) && l.contains(operator));
            let line = start.zip(at).map_or(0, |(s, a)| s + a + 1);
            (line, change, function)
        })
        .collect()
}

/// The lines of the function that starts at `start`, up to its closing `}` at the start of a line.
fn body_of<'a>(lines: &'a [&'a str], start: usize) -> &'a [&'a str] {
    let rest = lines.get(start..).unwrap_or_default();
    let end = rest.iter().position(|l| *l == "}").unwrap_or(rest.len());
    rest.get(..end).unwrap_or_default()
}

/// The seven caught mutants with their lines in the real `tokens.rs`.
fn caught() -> Vec<(usize, &'static str, &'static str)> {
    lines_in(&read(TOKENS))
}

fn read(path: &str) -> String {
    fs::read_to_string(headla_arch::source_scan::root().join(path)).unwrap_or_default()
}

/// The lines of an equivalent list `list` that excuse one of [`CAUGHT`]: a `tokens.rs` entry with the same
/// change and function, at the same line or with no line (the gate then matches it at any line).
fn excused(list: &str) -> Vec<&str> {
    list.lines().filter(|entry| excuses(entry)).collect()
}

/// Whether one raw list line excuses a caught mutant, read the way `reviewed()` in
/// `.github/scripts/merge_gate_stages/mutants.py` reads it: the line stripped, comment and reasonless lines skipped,
/// the entry before ` # ` parsed by `ENTRY` (optional line and column), every part stripped. Any column matches,
/// because this test does not know the columns cargo-mutants reports.
fn excuses(raw: &str) -> bool {
    let line = raw.trim();
    if line.is_empty() || line.starts_with('#') {
        return false;
    }
    let (entry, reason) = line.split_once(" # ").unwrap_or((line, ""));
    let Some((file, at, what)) = parse_entry(entry.trim()) else {
        return false;
    };
    let what = what.trim();
    if file != TOKENS || what.is_empty() || reason.trim().is_empty() {
        return false;
    }
    caught().iter().any(|(n, change, function)| {
        what == format!("replace {change} in {function}") && at.is_none_or(|a| a == *n)
    })
}

#[test]
fn no_equivalent_mutant_is_one_the_watchdog_catches() {
    let list = read(".github/mutants-equivalent.txt");
    assert!(
        list.contains("equivalent mutants"),
        "the equivalent list was not read"
    );
    let caught = excused(&list);
    assert!(
        caught.is_empty(),
        "the watchdog test catches these: {caught:#?}"
    );
}

/// The entries of an equivalent list `list` that name no line: each would excuse its change on every line of the file.
fn without_a_line(list: &str) -> Vec<&str> {
    let entries = list.lines().filter(|l| !l.trim().starts_with('#'));
    entries
        .filter(|l| parse_entry(l.trim()).is_some_and(|(_, at, _)| at.is_none()))
        .collect()
}

// The gate refuses such an entry too (`merge_gate_verdicts.rs`), but only in a run that mutates something.
#[test]
fn every_equivalent_mutant_is_listed_with_its_line() {
    let list = read(".github/mutants-equivalent.txt");
    assert_eq!(without_a_line(&list), Vec::<&str>::new());
    let (named, bare) = (
        "a.rs:4:2: replace a with b # c",
        "a.rs: replace a with b # c",
    );
    let planted = format!("# a.rs: a comment\n{named}\n{bare}\n");
    assert_eq!(without_a_line(&planted), [bare]);
}

#[test]
fn each_of_the_seven_names_is_matched_with_or_without_its_line_and_nothing_else_is() {
    let reason = "# the loop never ends";
    let caught = caught();
    let (run, comment) = (caught[0].0, caught[2].0);
    let mut planted: Vec<String> = caught
        .iter()
        .map(|(n, what, f)| format!("{TOKENS}:{n}: replace {what} in {f} {reason}"))
        .collect();
    planted.push(format!(
        "{TOKENS}: replace += with *= in raw_end # other words"
    ));
    // The gate also reads `<file>:<line>:<column>: <change>` and strips the spaces around each part.
    planted.push(format!("{TOKENS}:{run}:15: replace += with *= in run # x"));
    planted.push(format!(
        "  {TOKENS}:{comment}:9:   replace += with -= in block_comment_end   #  spaced  "
    ));
    let names = planted.join("\n");
    assert_eq!(excused(&names).len(), 10, "{names}");
    let others = [
        format!("{TOKENS}:66: replace + with * in tokens # loop never ends"),
        format!("{TOKENS}:999: replace += with *= in run # the loop never ends"),
        format!("{TOKENS}:{run}: replace += with -= in run # the loop never ends"),
        format!("{TOKENS}:999:15: replace += with *= in run # the loop never ends"),
        format!("# {TOKENS}:{run}: replace += with *= in run # a comment line"),
        format!("{TOKENS}:{run}: replace += with *= in run"),
        "crates/core/src/sum.rs:104: replace += with *= in run # the loop never ends".to_string(),
    ];
    for entry in &others {
        assert!(excused(entry).is_empty(), "{entry} was matched");
    }
}

#[test]
fn each_named_line_still_holds_its_change_in_its_function() {
    let source = read(TOKENS);
    let lines: Vec<&str> = source.lines().collect();
    for (&(function, _, text), (at, what, _)) in CAUGHT.iter().zip(lines_in(&source)) {
        assert!(
            at > 0,
            "no line of `{function}` holds `{text}` with its change"
        );
        let line = lines.get(at - 1).copied().unwrap_or_default();
        let operator = what.split(' ').next().unwrap_or_default();
        assert!(
            line.contains(operator),
            "{TOKENS}:{at} holds no `{operator}`: {line}"
        );
        let above = lines.get(..at).unwrap_or_default();
        let owner = above.iter().rev().find(|l| l.starts_with("fn "));
        let named = format!("fn {function}(");
        assert!(
            owner.is_some_and(|l| l.starts_with(&named)),
            "{TOKENS}:{at} is not in `{function}`: {owner:?}"
        );
    }
    // Issue #775: an edit above the functions moves every derived line with it.
    let moved = lines_in(&format!("// one\n// two\n{source}"));
    for ((was, _, function), (now, _, _)) in lines_in(&source).into_iter().zip(moved) {
        assert_eq!(
            now,
            was + 2,
            "the line of `{function}` did not follow the edit"
        );
    }
}
