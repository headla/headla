//! Test schema rule (issue #1265): a test that connects to a schema of a fixed name leaves it in the shared database, and the next
//! run after a change of the first migration fails with `Migrate(VersionMismatch(1))` although the code is right. So each test
//! function that hands a fixed text to a connection (`config("x")`, any value of the field `pg_schema`, a wrapper such as
//! `database("x")`, or a name bound first with `let`, `for`, `const` or `static`) has to drop its schema itself (`drop_schema`). A
//! name made with `format!(…)` and the process id is a throwaway name, and a text that is no valid schema name (`"Not-Valid"`, which
//! the test expects to be refused) makes no schema. Each element of a list is followed. A name that the rule cannot follow (one bound
//! by a pattern or by a closure, a constant of another file) is reported like a fixed one (issue #1791); only the result of a call
//! or a macro and a field of a value made elsewhere (`env.schema`) are taken for throwaway names. Comments are not read.

mod bound;
#[cfg(test)]
mod bound_tests;
mod origins;
#[cfg(test)]
mod planted_tests;

use crate::comments::without_rust_comments;
use crate::icon_buttons::scan::after_matching;
use origins::{parts, until, Names, Origin};
use std::collections::BTreeSet;

/// The folders whose test files the rule reads.
const FOLDERS: [&str; 5] = [
    "crates/db/tests/",
    "crates/api/tests/",
    "crates/server/tests/",
    "crates/services/tests/",
    "crates/testkit/",
];

/// What drops a schema at the end of a test.
const DROP: &str = "drop_schema";

/// The field that names the schema of a connection.
const FIELD: &str = "pg_schema";

/// A function of a test file: its name, its parameters and where its body stands in the text.
struct Func {
    name: String,
    params: Vec<String>,
    body: std::ops::Range<usize>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The identifier at the start of `text`.
fn word(text: &str) -> &str {
    let end = text.find(|c: char| !is_word(c)).unwrap_or(text.len());
    &text[..end]
}

/// The functions of `text` that have a body.
fn functions(text: &str) -> Vec<Func> {
    let mut found = vec![];
    for (at, _) in text.match_indices("fn ") {
        if text[..at].chars().next_back().is_some_and(is_word) {
            continue;
        }
        let name = word(&text[at + 3..]).to_string();
        let Some(open) = text[at..].find('(').map(|i| at + i) else {
            continue;
        };
        let after = after_matching(text, open);
        let Some(brace) = text[after..].find(['{', ';']).map(|i| after + i) else {
            continue;
        };
        if name.is_empty() || !text[brace..].starts_with('{') {
            continue;
        }
        let params = text[open + 1..after - 1]
            .split(',')
            .filter_map(|p| p.split_once(':'))
            .map(|(p, _)| word(p.trim().trim_start_matches("mut ")).to_string())
            .collect();
        let body = brace..after_matching(text, brace);
        found.push(Func { name, params, body });
    }
    found
}

/// The argument number `n` of the call whose `(` stands at `open`; None when the call has fewer (another function of that name).
fn nth_arg(text: &str, open: usize, n: usize) -> Option<&str> {
    let args = parts(&text[open + 1..]);
    args.get(n).copied().filter(|arg| !arg.trim().is_empty())
}

/// Where `part`, a piece of `text`, starts in it.
fn offset(text: &str, part: &str) -> usize {
    part.as_ptr() as usize - text.as_ptr() as usize
}

/// Does `head` end in `Type::`: a method of a type (`TlsServer::start`) is no function of the tests.
fn on_a_type(head: &str) -> bool {
    let path = head.strip_suffix("::").unwrap_or("");
    let at = path.rfind(|c: char| !is_word(c)).map_or(0, |i| i + 1);
    path[at..].chars().next().is_some_and(char::is_uppercase)
}

/// Each value that the field `pg_schema` gets in `text`: in a `DbConfig { … }`, also in the short form without a value, or by an
/// assignment to the field.
fn field_values(text: &str) -> Vec<&str> {
    let value_at = |i: usize| {
        let (own, tail) = text[i..].split_at(FIELD.len());
        let tail = tail.trim_start();
        match text[..i].trim_end().chars().next_back()? {
            '{' | ',' if tail.starts_with([',', '}']) => Some(own),
            '{' | ',' => Some(until(tail.strip_prefix(':')?, ",")),
            '.' if !tail.starts_with("==") => Some(until(tail.strip_prefix('=')?, ";")),
            _ => None,
        }
    };
    let places = text.match_indices(FIELD);
    places.filter_map(|(i, _)| value_at(i)).collect()
}

/// Each value in `text` that names a schema for a connection: of the field `pg_schema`, or the schema argument of a function of
/// `wrappers`.
fn connections<'a>(text: &'a str, wrappers: &Wrappers) -> Vec<&'a str> {
    let mut args = field_values(text);
    for (name, n) in wrappers {
        for (i, _) in text.match_indices(&format!("{name}(")) {
            let head = &text[..i];
            let part_of_a_word = head.chars().next_back().is_some_and(is_word);
            if !part_of_a_word && !head.ends_with("fn ") && !on_a_type(head) {
                args.extend(nth_arg(text, i + name.len(), *n));
            }
        }
    }
    args
}

/// The functions that pass a parameter on to a connection, with the number of that parameter; once for each such parameter.
type Wrappers = BTreeSet<(String, usize)>;

/// Is `helper` a file of shared test helpers (`common/…`) of the crate that `user` is in?
fn helper_of(helper: &str, user: &str) -> bool {
    let crate_of = |p: &str| p.split('/').take(2).collect::<Vec<_>>().join("/");
    helper.contains("common") && crate_of(helper) == crate_of(user)
}

/// The wrappers found in each file: the number of the file, the name and the number of the parameter.
type Known = BTreeSet<(usize, String, usize)>;

/// The wrappers a call in file `own` can mean: a function the file defines itself is the one it calls (`config` of `tls.rs` takes a
/// URL, not a schema); a name it does not define is one when a helper file (`common/…`) of its own crate makes it one.
fn visible(files: &[(String, String)], known: &Known, own: usize) -> Wrappers {
    let mut defined = BTreeSet::new();
    defined.extend(functions(&files[own].1).into_iter().map(|f| f.name));
    let mut seen = Wrappers::new();
    for (file, name, n) in known {
        if *file == own || (!defined.contains(name) && helper_of(&files[*file].0, &files[own].0)) {
            seen.insert((name.clone(), *n));
        }
    }
    seen
}

/// The functions that pass one of their own parameters on to a connection: calling one with a fixed text names a schema too.
fn wrappers(files: &[(String, String)]) -> Known {
    let mut known = Known::new();
    loop {
        let before = known.len();
        for (i, (_, text)) in files.iter().enumerate() {
            let seen = visible(files, &known, i);
            let names = Names::of(text);
            for value in connections(text, &seen) {
                let own = names.function_at(offset(text, value));
                if let (Some(f), Origin::Parameter(n)) = (own, names.origin(value)) {
                    known.insert((i, f.name.clone(), n));
                }
            }
        }
        if known.len() == before {
            return known;
        }
    }
}

/// `path:line` of each schema name, fixed or not to be followed, that a test function of the test folders hands to a connection and
/// never drops.
pub fn fixed_schema_names(sources: &[(String, String)]) -> Vec<String> {
    let files: Vec<(String, String)> = sources
        .iter()
        .filter(|(p, _)| FOLDERS.iter().any(|f| p.starts_with(f)) && !p.contains("/src/"))
        .map(|(p, t)| (p.clone(), without_rust_comments(t)))
        .collect();
    let known = wrappers(&files);
    let mut found = BTreeSet::new();
    for (i, (path, text)) in files.iter().enumerate() {
        let seen = visible(&files, &known, i);
        let names = Names::of(text);
        for value in connections(text, &seen) {
            let at = offset(text, value);
            let kept = |f: &Func| !text[f.body.clone()].contains(DROP);
            let fixed = matches!(names.origin(value), Origin::Fixed | Origin::Unknown);
            if fixed && names.function_at(at).is_some_and(kept) {
                found.insert((text[..at].matches('\n').count() + 1, path.clone()));
            }
        }
    }
    found.into_iter().map(|(n, p)| format!("{p}:{n}")).collect()
}
