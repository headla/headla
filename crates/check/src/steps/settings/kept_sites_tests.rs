//! Finds the calls that save project settings and are not reached through [`kept`](super::kept) (review of issue #463: the
//! first check looked at whole files, so a second save beside a kept one went unnoticed). Each save call site is checked on its
//! own: it sits inside a `kept::kept(...)` call, or the function around it is called only from places that are reached that way.
//! A function is matched by name: in its own file a plain call, in another file a call through a path (`::name(`). A name that is
//! also used elsewhere only makes the check stricter. A space in a searched text stands for any run of spaces and line breaks,
//! or none, so a call that rustfmt split over several lines is still found (review of issue #463).

use std::collections::HashSet;

/// The text that makes a call site save project settings: the API call, the shared save helper, the settings page's Save.
const SAVES: [&str; 3] = ["\"PATCH\", \"/settings\"", "kept::save(", "project-save"];
/// The calls that put the settings back: through the API only, and also with the admin browser opened again.
const WRAPS: [&str; 2] = ["kept::kept(", "kept::kept_page("];

/// The save call sites that are not reached through `kept::kept`, as `file:line in function`. `own` names the functions,
/// as (file, function, reason), that put the settings back on their own.
pub fn unkept_saves(files: &[(String, String)], own: &[(&str, &str, &str)]) -> Vec<String> {
    let mut out = vec![];
    for (i, (name, text)) in files.iter().enumerate() {
        for at in SAVES.iter().flat_map(|m| found(text, m)) {
            let around = enclosing_fn(text, at).unwrap_or("");
            let exempt = own.iter().any(|(f, func, _)| f == name && *func == around);
            if !exempt && !reached(files, i, at, &HashSet::new()) {
                let line = text[..at].matches('\n').count() + 1;
                out.push(format!("{name}:{line} in {around}"));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Is the place `at` of file `i` inside a `kept::kept(...)` call, or is its function called only from such places?
fn reached(files: &[(String, String)], i: usize, at: usize, seen: &HashSet<String>) -> bool {
    let text = &files[i].1;
    if kept_spans(text).iter().any(|(from, to)| (*from..*to).contains(&at)) {
        return true;
    }
    let Some(func) = enclosing_fn(text, at) else {
        return false;
    };
    let mut seen = seen.clone();
    if !seen.insert(format!("{i}:{func}")) {
        return false;
    }
    let sites = calls(files, i, func);
    !sites.is_empty() && sites.iter().all(|(j, place)| reached(files, *j, *place, &seen))
}

/// The byte ranges of the arguments of every call in `text` that puts the settings back.
fn kept_spans(text: &str) -> Vec<(usize, usize)> {
    WRAPS
        .iter()
        .flat_map(|w| text.match_indices(w).map(|(at, _)| at + w.len() - 1))
        .map(|open| (open, closing(text, open)))
        .collect()
}

/// The places in `text` where `searched` starts, a space in it standing for any run of whitespace in `text` (or none).
fn found(text: &str, searched: &str) -> Vec<usize> {
    let mut parts = searched.split_whitespace();
    let Some(first) = parts.next() else {
        return vec![];
    };
    let rest: Vec<&str> = parts.collect();
    text.match_indices(first)
        .map(|(at, _)| at)
        .filter(|at| {
            let mut tail = &text[at + first.len()..];
            rest.iter().all(|part| {
                tail = tail.trim_start();
                let ok = tail.starts_with(part);
                tail = tail.get(part.len()..).unwrap_or("");
                ok
            })
        })
        .collect()
}

/// The place of the `)` that closes the `(` at `open`, skipping string literals; the end of `text` when it never closes.
fn closing(text: &str, open: usize) -> usize {
    let (mut depth, mut in_str, mut escaped) = (0usize, false, false);
    for (k, c) in text[open..].char_indices() {
        match (in_str, escaped, c) {
            (true, true, _) => escaped = false,
            (true, false, '\\') => escaped = true,
            (true, false, '"') | (false, _, '"') => in_str = !in_str,
            (false, _, '(') => depth += 1,
            (false, _, ')') => {
                depth -= 1;
                if depth == 0 {
                    return open + k;
                }
            }
            _ => {}
        }
    }
    text.len()
}

/// The name of the last function started before `at` in `text`.
fn enclosing_fn(text: &str, at: usize) -> Option<&str> {
    let start = text[..at].rfind("fn ")? + 3;
    let rest = &text[start..];
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    (end > 0).then(|| &rest[..end])
}

/// The calls of function `func` of file `i`: plain calls in its own file, calls through a path in the others.
fn calls(files: &[(String, String)], i: usize, func: &str) -> Vec<(usize, usize)> {
    let called = format!("{func}(");
    let mut out = vec![];
    for (j, (_, text)) in files.iter().enumerate() {
        for (at, _) in text.match_indices(&called) {
            let before = &text[..at];
            let plain = j == i && !before.ends_with("fn ") && !before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.' || c == ':');
            if plain || before.ends_with("::") {
                out.push((j, at));
            }
        }
    }
    out
}
