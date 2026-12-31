//! How the tests of the equivalent list (`merge_gate_equivalent_list.rs`, `merge_gate_equivalent_features.rs`)
//! read it: one entry parsed the way the gate's `ENTRY` pattern does, and the entries whose named code is only
//! built with a feature (issue #959).

// Each test file that holds this module uses a part of it.
#![allow(dead_code)]

mod feature_gate;
mod function;
mod literal;

#[allow(unused_imports)]
pub use feature_gate::behind_a_feature;

/// `ENTRY` (`^(?P<file>.+?)(?::(?P<line>\d+)(?::(?P<col>\d+))?)?: (?P<what>.+)$`) by hand: the file is the
/// shortest prefix after which `[:<line>[:<column>]]: <change>` follows, the line and column tried first.
pub fn parse_entry(entry: &str) -> Option<(&str, Option<usize>, &str)> {
    entry
        .char_indices()
        .skip(1)
        .find_map(|(i, _)| Some((entry.get(..i)?, tail(entry.get(i..)?)?)))
        .map(|(file, (at, what))| (file, at, what))
}

/// `[:<line>[:<column>]]: <change>` with a non-empty change: (line, change).
fn tail(rest: &str) -> Option<(Option<usize>, &str)> {
    if let Some((n, after)) = number(rest) {
        if let Some((_, after_col)) = number(after) {
            if let Some(w) = what(after_col) {
                return Some((Some(n), w));
            }
        }
        if let Some(w) = what(after) {
            return Some((Some(n), w));
        }
    }
    what(rest).map(|w| (None, w))
}

/// `: <change>` with a non-empty change: the change.
fn what(s: &str) -> Option<&str> {
    s.strip_prefix(": ").filter(|w| !w.is_empty())
}

/// `:<digits>` at the start of `s`: (the number, the text after it).
fn number(s: &str) -> Option<(usize, &str)> {
    let digits = s.strip_prefix(':')?;
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    Some((digits.get(..end)?.parse().ok()?, digits.get(end..)?))
}
