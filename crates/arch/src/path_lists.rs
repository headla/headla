//! No handler holds a list of API paths (issue #1374): a list written by hand repeats what the router and the OpenAPI document know and
//! goes out of date. A handler may name one address at a time; an array with two or more of them is a list.

use crate::comments::without_rust_comments;
use crate::gated_code::production;
use crate::icon_buttons::scan::{char_literal_end, skip_string};

/// Is `text` (without its quotes) the path of a route: a `/` and a name or a parameter after it?
fn is_path(text: &str) -> bool {
    let after = text.strip_prefix('/').and_then(|t| t.chars().next());
    after.is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '{' | ':'))
}

/// The names of the constants of `code` that hold one path (`const INFO: &str = "/server/info"`).
fn path_names(code: &str) -> Vec<&str> {
    code.split(';')
        .filter_map(|statement| {
            let (head, value) = statement.rsplit_once('=')?;
            let value = value.trim().strip_prefix('"')?.strip_suffix('"')?;
            let (_, name) = head.rsplit_once("const ").or(head.rsplit_once("static "))?;
            let name = name.split(':').next()?.trim();
            is_path(value).then_some(name)
        })
        .collect()
}

/// How many paths stand in the text of an array: its strings that are one, and the names of constants that hold one.
fn paths_in(array: &str, names: &[&str]) -> usize {
    // Every second piece between quotes is a string.
    let pieces = || array.split('"').enumerate();
    let written = pieces().filter(|(i, s)| i % 2 == 1 && is_path(s)).count();
    let named = pieces()
        .filter(|(i, _)| i % 2 == 0)
        .flat_map(|(_, code)| code.split(|c: char| !(c.is_alphanumeric() || c == '_')))
        .filter(|word| names.contains(word))
        .count();
    written + named
}

/// The square brackets of `code` with their offsets; one in a string or a character literal is none.
fn brackets(code: &str) -> Vec<(usize, char)> {
    let (mut found, mut code_from) = (vec![], 0);
    for (at, c) in code.char_indices() {
        if at < code_from {
            continue;
        }
        match c {
            '"' => code_from = skip_string(code.as_bytes(), at),
            '\'' => code_from = char_literal_end(code, at).unwrap_or(at),
            '[' | ']' => found.push((at, c)),
            _ => {}
        }
    }
    found
}

/// Does the `[` at `at` open an array? The one of an attribute (`#[…]`) or of an index (`v["/x"]`) does not.
fn opens_array(code: &str, at: usize) -> bool {
    let before = code[..at].trim_end().chars().next_back();
    !before.is_some_and(|c| c.is_alphanumeric() || "#_)]".contains(c))
}

/// The offsets in `code` of the arrays that list paths, also in the arrays they hold; of nested ones, the outermost.
fn lists(code: &str) -> Vec<usize> {
    let names = path_names(code);
    // For each bracket that is still open: its offset, and how many lists were found before it.
    let (mut open, mut found) = (vec![], vec![]);
    for (at, c) in brackets(code) {
        if c == '[' {
            open.push((at, found.len()));
        } else if let Some((start, before)) = open.pop() {
            if opens_array(code, start) && paths_in(&code[start..at], &names) > 1 {
                found.truncate(before);
                found.push(start);
            }
        }
    }
    found
}

/// The lists of paths in the handlers of `sources` (path, text), as `file:line: …`.
pub fn hand_written(sources: &[(String, String)]) -> Vec<String> {
    let handler = |p: &str| {
        p.starts_with("crates/api/src/") && p.contains("handlers") && !p.ends_with("_tests.rs")
    };
    let mut out = vec![];
    for (path, text) in sources.iter().filter(|(p, _)| handler(p)) {
        let code = without_rust_comments(&production(text));
        for at in lists(&code) {
            let line = code[..at].matches('\n').count() + 1;
            out.push(format!("{path}:{line}: a hand-written list of API paths"));
        }
    }
    out
}
