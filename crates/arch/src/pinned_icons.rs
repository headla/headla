//! Icon rules: the admin has one icon system, the pinned Lucide set (`docs/lucide.md`). There is no
//! hand-drawn icon file, no `<svg>` element written in a component except the Lucide components and the
//! logo (which keeps its own drawing until the brand work of issue #132), and every icon name used in the
//! admin or in the demo content is a name of the pinned file `admin/assets/lucide/icons.json`.

use crate::comments::without_rust_comments;
use crate::icon_calls::with_one_icon_call;
use std::collections::BTreeSet;

/// Files that may write an `svg` element: the two Lucide components and the logo.
pub const SVG_HOMES: [&str; 2] = [
    "admin/src/components/icons/lucide/icon.rs",
    "admin/src/components/icons/logo.rs",
];

/// Files under `admin/src` named `icons.rs` (the hand-drawn icons of old).
pub fn hand_drawn_icon_files(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .map(|(p, _)| p.clone())
        .filter(|p| p.starts_with("admin/src/") && p.ends_with("/icons.rs"))
        .collect()
}

/// Files of the admin that write an `svg {` element outside [`SVG_HOMES`].
pub fn svg_outside_the_icon_components(sources: &[(String, String)]) -> Vec<String> {
    sources
        .iter()
        .filter(|(p, _)| p.starts_with("admin/src/") && !SVG_HOMES.contains(&p.as_str()))
        .filter(|(_, text)| {
            text.lines()
                .any(|l| !l.trim_start().starts_with("//") && l.contains("svg {"))
        })
        .map(|(p, _)| p.clone())
        .collect()
}

/// The text between the opening `"` at the start of `rest` and the next one.
fn quoted(rest: &str) -> Option<&str> {
    let inside = rest.strip_prefix('"')?;
    Some(&inside[..inside.find('"')?])
}

/// Every literal that follows `marker` in `code`, wherever it stands: several on one line, or after a line break.
fn literals_after<'a>(code: &'a str, marker: &'a str) -> impl Iterator<Item = &'a str> {
    code.match_indices(marker)
        .filter_map(move |(at, _)| quoted(code[at + marker.len()..].trim_start()))
}

/// The literal of the `name:` property of every `Lucide` element in `code`, wherever the property stands in the element and with any
/// white space around the brace.
fn lucide_names(code: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for (at, _) in code.match_indices("Lucide") {
        let in_word = code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
        let Some(body) = code[at + 6..].trim_start().strip_prefix('{') else {
            continue;
        };
        if in_word {
            continue;
        }
        let mut depth = 1;
        let end = body
            .char_indices()
            .find(|&(_, c)| {
                depth += i32::from(c == '{') - i32::from(c == '}');
                depth == 0
            })
            .map_or(body.len(), |(i, _)| i);
        let props = &body[..end];
        for (p, _) in props.match_indices("name:") {
            if !props[..p].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                out.extend(quoted(props[p + 5..].trim_start()));
            }
        }
    }
    out
}

/// The icon names written as literals: `icons::icon("x", 16)` (also by an imported name, an alias or a longer path),
/// `Lucide { … name: "x" … }` (on any lines, in any order), `icon: "x"` (the labels of a status, the demo collections) and the arms of `badge_icon`.
/// Every name counts, also the second on a line and one on the line after its marker; only the arms of `badge_icon` are read one for each line.
pub fn icon_names(sources: &[(String, String)]) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for (path, text) in sources {
        let in_scope =
            path.starts_with("admin/src/") || path.starts_with("crates/services/src/system/seed/");
        if !in_scope || path.contains("_tests") {
            continue;
        }
        let code = with_one_icon_call(path, &without_rust_comments(text));
        for name in lucide_names(&code) {
            out.insert((path.clone(), name.to_string()));
        }
        for marker in ["icons::icon(", "icon:"] {
            for name in literals_after(&code, marker) {
                out.insert((path.clone(), name.to_string()));
            }
        }
        let mut in_badge_icon = false;
        for line in code.lines() {
            if line.contains("fn badge_icon(") {
                in_badge_icon = true;
            } else if in_badge_icon && line.starts_with('}') {
                in_badge_icon = false;
            } else if in_badge_icon && line.contains("=> \"") {
                let arrow = line.find("=>").unwrap_or(0);
                if let Some(name) = quoted(line[arrow + 2..].trim_start()) {
                    out.insert((path.clone(), name.to_string()));
                }
            }
        }
    }
    out
}

/// The names (with the file) that are not in the pinned set.
pub fn names_not_in_the_set(
    used: &BTreeSet<(String, String)>,
    pinned: &BTreeSet<String>,
) -> Vec<String> {
    used.iter()
        .filter(|(_, name)| !pinned.contains(name))
        .map(|(path, name)| format!("{path}: {name}"))
        .collect()
}
