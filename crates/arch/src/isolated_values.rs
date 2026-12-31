//! Issue #1324: a value of the project (the name of a collection, a field, a role, a file, an address) inside a translated sentence of the
//! admin is set apart from the words around it, so a Latin name does not change the order of an Arabic sentence. A `t!` call therefore passes
//! such a value through `i18n::isolate` (or `isolate_each` for a list), or passes a variable that the same file made with it. Every placeholder
//! is judged, whatever its name (issue #2001); one that holds a number or a translated word is listed as `Plain`, with the reason.

use crate::comments::without_rust_comments;
use crate::gated_code::{is_test_only, production, test_only};

/// Placeholders that hold no bare value of the project: those of `names` in the messages that start with `key` (every message when it is empty).
#[derive(Debug)]
pub struct Plain {
    pub key: &'static str,
    pub names: &'static [&'static str],
    pub reason: &'static str,
}

impl Plain {
    /// Does this entry say that the placeholder `name` of the message `key` is plain?
    fn covers(&self, key: &str, name: &str) -> bool {
        key.starts_with(self.key) && self.names.contains(&name)
    }
}

/// One argument of a `t!` call: the file, the message, the placeholder and what is given for it.
#[derive(Debug, PartialEq, Eq)]
pub struct Bare {
    pub path: String,
    pub key: String,
    pub name: String,
}

/// The parts of `text` between the commas that stand in no bracket, up to the bracket that closes it.
fn arguments(text: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth) = (vec![], 0, 0usize);
    for (at, c) in text.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => {
                out.push(&text[from..at]);
                break;
            }
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&text[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    out.into_iter().map(str::trim).collect()
}

/// Is `value` set apart: by a call here, or as a variable of `code` that was made with one?
fn set_apart(code: &str, value: &str) -> bool {
    value.contains("isolate") || code.contains(&format!("let {value} = isolate"))
}

/// Every placeholder of the admin files among `files` that is given a value which is not set apart, whatever its name is.
fn bare(files: &[(String, String)]) -> Vec<Bare> {
    let tests = test_only(files);
    let mut out = vec![];
    for (path, text) in files {
        if !path.starts_with("admin/src/")
            || path.starts_with("admin/src/i18n/")
            || is_test_only(path, &tests)
        {
            continue;
        }
        let code = without_rust_comments(&production(text));
        for (at, call) in code.match_indices("t!(") {
            let before = code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let given = arguments(&code[at + call.len()..]);
            let Some(key) = given.first().map(|k| k.trim_matches('"')) else {
                continue;
            };
            let pairs = given.iter().skip(1).filter_map(|a| a.split_once('='));
            for (name, value) in pairs.map(|(n, v)| (n.trim(), v.trim())) {
                if !set_apart(&code, value) {
                    out.push(Bare {
                        path: path.clone(),
                        key: key.to_string(),
                        name: name.to_string(),
                    });
                }
            }
        }
    }
    out
}

/// The placeholders that are given a bare value and that no entry of `plain` excuses.
pub fn bare_values(files: &[(String, String)], plain: &[Plain]) -> Vec<Bare> {
    let excused = |b: &Bare| plain.iter().any(|p| p.covers(&b.key, &b.name));
    bare(files).into_iter().filter(|b| !excused(b)).collect()
}

/// The entries of `plain`, as "key name", that excuse nothing any more: the message is gone, or its value is set apart now.
pub fn needless(files: &[(String, String)], plain: &[Plain]) -> Vec<String> {
    let found = bare(files);
    let each = plain
        .iter()
        .flat_map(|p| p.names.iter().map(move |name| (p.key, *name)));
    each.filter(|(key, name)| {
        !found
            .iter()
            .any(|b| b.name == *name && b.key.starts_with(key))
    })
    .map(|(key, name)| format!("{key} {name}"))
    .collect()
}
