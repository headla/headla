//! The check of the copies found against the baseline text. Its line `total: <n> lines` (the last, so the file stays sorted)
//! must equal the duplicated lines found, so it can only be lowered: a rise fails, and so does a fall until the total is
//! lowered to match. Every other entry is one file that holds a copied block ([`super::entries`]). A new, grown, swapped or extra copy fails,
//! a listed one that is gone fails until its line is deleted, and the failure names the place of every copy whose entry is
//! new or changed. Every stale line is named on its own (`stale baseline entry: <line>; remove it`), and a text with more than
//! one total (a union merge, issue #825, keeps both sides) is refused with the one to keep. This compares with the baseline of the same tree only: the merge gate's stage
//! `.github/scripts/merge_gate_stages/baselines.py` (issue #629) refuses a raised total, a raised `, <n> times` count or a
//! new entry compared with the merge base, so the list only shrinks.

use super::{entries, keys_of, total_lines, Duplicate};
use crate::baseline;

/// The prefix of the line that holds the total.
const TOTAL: &str = "total: ";

/// Compare `found` with the baseline text; what is wrong, with where the new copies are, or nothing.
pub fn check(found: &[Duplicate], baseline_text: &str) -> Result<(), String> {
    let (totals, listed) = split(baseline_text)?;
    let now = entries(found);
    let mut problems = vec![];
    if let Err(e) = baseline::compare("duplication", &listed, &now) {
        problems.push(e);
    }
    let (lines, total) = (total_lines(found), totals.last().copied().unwrap_or(0));
    if totals.len() > 1 {
        problems.push(format!(
            "duplication: the baseline holds {} total lines (a merge kept both sides); keep only `{TOTAL}{lines} lines` \
             (`cargo run -p headla-arch --bin fix-duplication-baseline` repairs a merged baseline)",
            totals.len()
        ));
    } else if lines > total {
        problems.push(format!(
            "duplication: the duplicated lines rose from {total} to {lines}; take the copy into one shared helper"
        ));
    } else if lines < total {
        problems.push(format!(
            "duplication: the duplicated lines fell from {total} to {lines}; lower the total to {lines} in the baseline"
        ));
    }
    if problems.is_empty() {
        return Ok(());
    }
    let old = baseline::parse(&listed);
    let new: Vec<&String> = now.iter().filter(|e| !old.contains(*e)).collect();
    let places: Vec<String> = found
        .iter()
        .filter(|d| {
            let keys = keys_of(d);
            new.iter()
                .any(|e| keys.iter().any(|(k, _)| e.starts_with(k.as_str())))
        })
        .map(ToString::to_string)
        .collect();
    if !places.is_empty() {
        problems.push(format!("where the new copies are:\n{}", places.join("\n")));
    }
    Err(problems.join("\n"))
}

/// The totals of the baseline text (one, or more after a union merge) and its other entries; a text without a total,
/// or with one that is not a number of lines, is an error.
fn split(text: &str) -> Result<(Vec<usize>, String), String> {
    let mut totals = vec![];
    let mut rest = String::new();
    for line in text.lines() {
        match total_of(line.trim()) {
            Some(n) => totals.push(n),
            None => {
                rest.push_str(line);
                rest.push('\n');
            }
        }
    }
    let totals: Option<Vec<usize>> = totals.into_iter().collect();
    match totals {
        Some(t) if !t.is_empty() => Ok((t, rest)),
        _ => Err("duplication: the baseline needs its `total: <n> lines` line".to_string()),
    }
}

/// The number of a `total: <n> lines` line: `None` for another line, `Some(None)` for a total that is not a number of lines.
pub(super) fn total_of(line: &str) -> Option<Option<usize>> {
    line.strip_prefix(TOTAL)
        .map(|n| n.strip_suffix(" lines").and_then(|n| n.trim().parse().ok()))
}

/// The line that holds a total of `lines`.
pub(super) fn total_line(lines: usize) -> String {
    format!("{TOTAL}{lines} lines")
}
