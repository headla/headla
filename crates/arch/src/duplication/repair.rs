//! The repair of the duplication baseline after a union merge (issue #842). `.gitattributes` merges the baseline with
//! `merge=union` (issue #825), so a merge of main never stops on it, but the merged text can hold two `total:` lines, lines
//! the other side deleted, and lines out of order. [`repair`] writes the text the check passes when only the merge is
//! wrong: the comment lines in their order, then the listed entries that are still found, sorted, then the one total.
//!
//! It never makes the rule weaker: it adds no entry that is not listed, writes a lower `, <n> times` count only where a
//! listed line has a higher one for the same block, and writes a total no higher than the lowest one listed. A real new or
//! grown copy still fails the check after it. Run it with `cargo run -p headla-arch --bin fix-duplication-baseline`.
//!
//! Layout rule of the baseline (issue #898): every comment and blank line sits above the first entry. The repair cannot
//! tell which entry a comment belongs to once the entries are sorted, so it moves every comment line to the top, keeping
//! their order; a comment written between entries or after the total ends up there. The test of the repair command
//! checks that the real baseline keeps this layout.

use super::{entries, ledger, total_lines, Duplicate};
use std::collections::BTreeSet;

/// The baseline text with what a union merge spoiled set right, for the copies `found`; see the module docs.
pub fn repair(found: &[Duplicate], baseline_text: &str) -> String {
    let now = entries(found);
    let mut comments = String::new();
    let mut kept = BTreeSet::new();
    let mut totals = vec![];
    for line in baseline_text.lines() {
        let entry = line.trim();
        if entry.is_empty() || entry.starts_with('#') {
            comments.push_str(line);
            comments.push('\n');
        } else if let Some(total) = ledger::total_of(entry) {
            totals.push(total);
        } else if let Some(still) = still_found(entry, &now) {
            kept.insert(still.clone());
        }
    }
    let mut out = comments;
    for entry in kept {
        out.push_str(&entry);
        out.push('\n');
    }
    if let Some(lowest) = totals.into_iter().flatten().min() {
        out.push_str(&ledger::total_line(lowest.min(total_lines(found))));
        out.push('\n');
    }
    out
}

/// The entry of `now` that keeps the listed `entry`: the same line, or the same block in the same file found fewer times.
fn still_found<'a>(entry: &str, now: &'a [String]) -> Option<&'a String> {
    let (key, times) = key_and_times(entry);
    now.iter().find(|e| {
        let (k, n) = key_and_times(e);
        k == key && n <= times
    })
}

/// An entry's file and block, and the times the file holds the block (one without `, <n> times`).
fn key_and_times(entry: &str) -> (&str, usize) {
    entry
        .rsplit_once(", ")
        .and_then(|(key, n)| Some((key, n.strip_suffix(" times")?.parse().ok()?)))
        .unwrap_or((entry, 1))
}
