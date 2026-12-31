//! Baselines: the offenders of a rule that the code does not meet yet.
//!
//! `baselines/<rule>.txt` holds one entry per line (blank lines and `#` comments are ignored). The
//! check fails for an offender that is not listed (new code must meet the rule) and for a listed
//! entry that no longer offends (delete it, so the list can only shrink), and for an entry listed twice. A rule that is met has no
//! file at all. This check reads only the baseline of its own tree: the merge gate's stage
//! `.github/scripts/merge_gate_stages/baselines.py` (issue #629) is what refuses a change that adds a
//! line compared with the merge base, so the list only shrinks.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

/// The entry lines of a baseline text, in order, repeats kept.
fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// The entries of a baseline text.
pub fn parse(text: &str) -> BTreeSet<String> {
    entries(text).map(str::to_string).collect()
}

/// The entries listed more than once (a union merge can keep one line twice, issue #843), each named once.
fn repeated(text: &str) -> BTreeSet<&str> {
    let mut seen = BTreeSet::new();
    entries(text).filter(|l| !seen.insert(*l)).collect()
}

/// Compare the offenders found with the baseline text; what is wrong, or nothing. A line listed twice fails too.
pub fn compare(rule: &str, baseline: &str, found: &[String]) -> Result<(), String> {
    let listed = parse(baseline);
    let found: BTreeSet<String> = found.iter().cloned().collect();
    let new: Vec<&String> = found.difference(&listed).collect();
    let stale: Vec<&String> = listed.difference(&found).collect();
    let mut problems: Vec<String> = repeated(baseline)
        .iter()
        .map(|l| format!("{rule}: duplicate baseline entry: {l}; remove it"))
        .collect();
    if !new.is_empty() {
        problems.push(format!(
            "{rule}: new offenders (fix the code; never add to the baseline): {new:?}"
        ));
    }
    if !stale.is_empty() {
        let lines: Vec<String> = stale
            .iter()
            .map(|l| format!("stale baseline entry: {l}; remove it"))
            .collect();
        problems.push(format!(
            "{rule}: stale entries, no longer offending (delete them from crates/arch/baselines/{rule}.txt):\n{}",
            lines.join("\n")
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// The file of a rule's baseline.
pub fn path(rule: &str) -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("baselines")
        .join(format!("{rule}.txt"))
}

/// [`compare`] with the baseline file of the rule (no file: an empty baseline).
pub fn verify(rule: &str, found: &[String]) -> Result<(), String> {
    let text = fs::read_to_string(path(rule)).unwrap_or_default();
    compare(rule, &text, found)
}
