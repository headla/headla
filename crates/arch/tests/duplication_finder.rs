//! How the finder of the duplication rule (issue #503, #612) picks its copies: a copy never starts over the tokens of one it
//! just closed, a later longer match is followed, and a run on too few lines never hides a real copy.
//!
//! A new test file: the closest is `duplication.rs`, but its cases of the rule and the real tree fill its 300 lines, so the
//! cases of how matches are chosen moved here with the fixture both share (`duplication_common`), as `duplication_baseline.rs`
//! did for the baseline.

mod duplication_common;

use duplication_common::{file, found, BLOCK};

// A new test: the closest is `a_third_appearance_of_a_listed_block_fails`, which checks the baseline of copies that do not
// overlap; this one checks that the finder itself never opens a second copy over tokens of one it just closed.
#[test]
fn a_copy_that_stops_does_not_start_another_over_its_own_last_tokens() {
    let all = found(&[
        file("a.rs", &format!("{BLOCK}fn w() {{}}\n")),
        file("b.rs", &format!("{BLOCK}fn y() {{}}\n")),
        file("c.rs", &format!("{BLOCK}fn y() {{}}\n")),
    ]);
    // First that copies are found at all: a finder that returns nothing must fail here, not pass the loop below.
    assert!(!all.is_empty(), "no copy found");
    let in_c: Vec<_> = all.iter().filter(|d| d.copy.path == "c.rs").collect();
    assert_eq!(in_c.len(), 1, "{all:?}");
    assert_eq!(in_c[0].first.path, "b.rs", "{all:?}");
    for (i, d) in all.iter().enumerate() {
        for e in &all[i + 1..] {
            let (x, y) = (&d.copy, &e.copy);
            let overlap = x.path == y.path && x.from <= y.to && y.from <= x.to;
            assert!(!overlap, "two copies over the same lines: {d} and {e}");
        }
    }
}

/// The words `t<from>` to `t<to - 1>`, one token each, with a line break after each index in `breaks`.
fn words(from: usize, to: usize, breaks: &[usize]) -> String {
    (from..to)
        .map(|i| format!("t{i}{}", if breaks.contains(&(i + 1)) { "\n" } else { " " }))
        .collect()
}

// A new test: the closest is `a_copy_that_stops_does_not_start_another_over_its_own_last_tokens`, which plants `BLOCK`
// whole in every file; this case needs one file that holds only the first window of a longer block.
#[test]
fn a_later_longer_match_is_followed() {
    // A line break every 8 tokens: a.rs's 50 tokens span 7 lines, so its match is a copy that counts on its own, and only
    // following the longer earlier place (b.rs) reports the whole block as one copy.
    let lines: Vec<usize> = (1..=15).map(|n| n * 8).collect();
    let block = words(0, 120, &lines);
    let all = found(&[
        file("a.rs", &format!("{}other code\n", words(0, 50, &lines))),
        file("b.rs", &block),
        file("c.rs", &block),
    ]);
    // The a.rs part is a kept copy in b.rs, so the line limit alone cannot explain the result below.
    assert!(
        all.iter()
            .any(|d| d.copy.path == "b.rs" && d.first.path == "a.rs"),
        "{all:?}"
    );
    let in_c: Vec<_> = all.iter().filter(|d| d.copy.path == "c.rs").collect();
    assert_eq!(in_c.len(), 1, "{all:?}");
    let d = in_c[0];
    assert_eq!((d.copy.from, d.copy.to), (1, 15), "{all:?}");
    assert_eq!(
        (d.first.path.as_str(), d.first.from, d.first.to),
        ("b.rs", 1, 15)
    );
}

// A new test: the closest is `a_short_block_or_one_on_few_lines_is_not_a_copy`, which only shows a short run is dropped;
// this one shows the dropped run does not hide a real copy that starts inside it.
#[test]
fn a_short_run_does_not_block_a_long_copy() {
    // Tokens 0..50 sit on 3 lines (too few) and overlap the copy of tokens 10..90, which spans 6 lines.
    let breaks = [17, 34, 50, 63, 76, 90];
    let all = found(&[
        file("a.rs", &format!("{}other code\n", words(0, 50, &breaks))),
        file("b.rs", &words(10, 90, &breaks)),
        file("c.rs", &words(0, 90, &breaks)),
    ]);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].to_string(), "c.rs:1-6 repeats b.rs:1-6");
}

// A new test, named in issue #731: the closest is `a_comment_inside_a_copy_does_not_change_its_lines` (`duplication.rs`),
// which puts a literal over several lines inside a copy and checks its size; this one ends the copy with such a literal and
// checks its last line, and that file is near its 300-line limit.
#[test]
fn a_copy_that_ends_in_a_literal_over_several_lines_reports_its_last_line() {
    let text = format!("{BLOCK}static S: &str = \"one\ntwo\nthree\"");
    let all = found(&[file("a.rs", &text), file("b.rs", &text)]);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].to_string(), "b.rs:1-13 repeats a.rs:1-13");
    assert_eq!(all[0].lines(), 13);
}
