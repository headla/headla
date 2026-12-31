//! Which lines of the equivalent list name code that is only built with a feature (issue #959): the named line,
//! or the named function when the line has no number, sits in an item under a `#[cfg(...)]` that names a feature,
//! in a file with such an inner attribute, or in a module declared under one. The code decides, never the words of
//! the reason. A function named without a line is found inside the `impl` or module its path names
//! (`function.rs`), and an attribute rustfmt wraps over several lines is read whole. The source is formatted by
//! rustfmt (checked by `cargo fmt --check`), so an item ends at the first line after its first one that starts at
//! the item's own indentation, outside a string literal or block comment (`literal.rs`).

use super::function::function_lines;
use super::literal::continued_lines;
use super::parse_entry;
use std::ops::RangeInclusive;

/// The lines of the equivalent list `list` (with a reason) whose named code `sources` (path, text) only build
/// with a feature, in the order of the list.
pub fn behind_a_feature<'a>(list: &'a str, sources: &[(String, String)]) -> Vec<&'a str> {
    list.lines()
        .filter(|raw| entry_behind_a_feature(raw.trim(), sources))
        .collect()
}

fn entry_behind_a_feature(line: &str, sources: &[(String, String)]) -> bool {
    if line.starts_with('#') {
        return false;
    }
    let Some((entry, reason)) = line.split_once(" # ") else {
        return false;
    };
    let Some((file, at, what)) = parse_entry(entry.trim()) else {
        return false;
    };
    let Some(text) = text_of(sources, file) else {
        return false;
    };
    let lines = at.map_or_else(|| function_lines(text, what.trim()), |n| vec![n]);
    !reason.trim().is_empty() && lines.into_iter().any(|n| gated(sources, file, n))
}

fn text_of<'a>(sources: &'a [(String, String)], path: &str) -> Option<&'a str> {
    sources
        .iter()
        .find(|(p, _)| p == path)
        .map(|(_, t)| t.as_str())
}

/// The 0-based first and last lines of every attribute that starts with `open` (`#[cfg(` or `#![cfg(`) and names
/// a feature, joined over the lines rustfmt wraps it onto (`#[cfg(any(`, `feature = "a",`, `))]`). `cfg_attr`
/// gates no code; `target_feature` is no feature of a crate.
fn feature_attributes<'a>(
    lines: &'a [&'a str],
    open: &'a str,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    lines
        .iter()
        .enumerate()
        .filter(move |(_, l)| l.trim().starts_with(open))
        .map(|(start, _)| {
            let rest = lines.iter().enumerate().skip(start);
            let mut through = rest.skip_while(|(_, l)| !l.contains(")]"));
            (start, through.next().map_or(start, |(end, _)| end))
        })
        .filter(|&(start, end)| names_a_feature(lines.get(start..=end).unwrap_or_default()))
}

/// Whether the attribute text `lines` names a feature: `feature =` as a word of its own (not `target_feature`,
/// nor the custom cfgs `featureless` or `feature_x`).
fn names_a_feature(lines: &[&str]) -> bool {
    let text = lines.concat();
    text.match_indices("feature").any(|(i, word)| {
        let before = text.get(..i).and_then(|b| b.chars().next_back());
        let after = text.get(i + word.len()..).unwrap_or_default();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && after.trim_start().starts_with('=')
    })
}

/// Whether the 1-based line `at` of the file `path` is only built with a feature.
fn gated(sources: &[(String, String)], path: &str, at: usize) -> bool {
    let Some(text) = text_of(sources, path) else {
        return false;
    };
    let lines: Vec<&str> = text.lines().collect();
    feature_attributes(&lines, "#![cfg(").next().is_some()
        || items_behind_a_feature(&lines).any(|r| r.contains(&at))
        || declared_behind_a_feature(sources, path)
}

/// The 1-based lines of every item under a `#[cfg(...)]` that names a feature, the attribute line first.
fn items_behind_a_feature<'a>(
    lines: &'a [&'a str],
) -> impl Iterator<Item = RangeInclusive<usize>> + 'a {
    let continued = continued_lines(lines);
    feature_attributes(lines, "#[cfg(")
        .map(move |(start, end)| start + 1..=item_last_line(lines, &continued, start, end))
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Whether `line` ends an item (`;`, `}` or `,` at its end), as the closing line of a block or a one-line item.
fn ends_an_item(line: &str) -> bool {
    line.trim_end().ends_with([';', '}', ','])
}

/// The 1-based last line of the item whose attribute is on the 0-based lines `start` to `end`: its first line
/// that is no attribute or comment, when it ends there, else the next line at the attribute's indentation that
/// ends it (a header over several lines, `) -> u8 {`, does not, nor a line `continued` inside a string literal).
fn item_last_line(lines: &[&str], continued: &[bool], start: usize, end: usize) -> usize {
    let own = lines.get(start).map_or(0, |l| indent(l));
    let Some(first) = first_code_line(lines, end + 1) else {
        return lines.len();
    };
    if lines.get(first).is_some_and(|l| ends_an_item(l)) {
        return first + 1;
    }
    let mut rest = lines.iter().enumerate().skip(first + 1);
    rest.find(|(n, l)| {
        !continued.get(*n).copied().unwrap_or(false) && indent(l) <= own && ends_an_item(l)
    })
    .map_or(lines.len(), |(n, _)| n + 1)
}

/// The 0-based first line from `from` on that is no comment and no part of an attribute: every attribute is
/// skipped whole, from its `#[` to the line that closes it with `]` (`#[derive(`, `    Debug,`, `)]`).
fn first_code_line(lines: &[&str], from: usize) -> Option<usize> {
    let mut at = from;
    loop {
        let line = lines.get(at)?.trim();
        if line.starts_with("#[") {
            let close = lines
                .iter()
                .skip(at)
                .position(|l| l.trim_end().ends_with(']'));
            at += close? + 1;
        } else if line.starts_with('/') {
            at += 1;
        } else {
            return Some(at);
        }
    }
}

/// Whether the module of the file `path` is declared (`mod <name>;`) behind a feature in its parent file, or in
/// a module that is (the parent's own declaration is followed up the same way).
fn declared_behind_a_feature(sources: &[(String, String)], path: &str) -> bool {
    let Some((dir, file)) = path.rsplit_once('/') else {
        return false;
    };
    let name = file.strip_suffix(".rs").unwrap_or(file);
    if ["lib", "main"].contains(&name) {
        return false;
    }
    let (dir, name) = match name {
        "mod" => match dir.rsplit_once('/') {
            Some(parts) => parts,
            None => return false,
        },
        _ => (dir, name),
    };
    let parents = ["mod.rs", "lib.rs", "main.rs"].map(|p| format!("{dir}/{p}"));
    let declaration = format!("mod {name};");
    parents
        .into_iter()
        .chain([format!("{dir}.rs")])
        .any(|parent| {
            let Some(text) = text_of(sources, &parent) else {
                return false;
            };
            let at = text.lines().position(|l| l.trim().ends_with(&declaration));
            at.is_some_and(|n| gated(sources, &parent, n + 1))
        })
}
