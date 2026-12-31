//! Every collection name the server gives the activity log as fixed text is an entry of `SYSTEM` in the admin (issue #1241): an entry that is
//! missing shows its key in every language, and its link leads to the items of a collection that does not exist.
//!
//! The name is the third argument of `Audit::new(` and `Audit::new_item(`, or the second of the three names `audit_of(` takes: a text, or a
//! constant of the same file. A constant that is not in the file cannot be read and is a fault, so the rule never passes by not knowing.
//! A name in a variable is a fault for the same reason (issue #1315), except in [`VARIABLES`]: there it is a collection of the project, or a
//! name that is read where the helper is called.

use crate::comments::{rust_strings, without_rust_comments};
use crate::gated_code::{production, scanned, test_only};
use std::collections::BTreeSet;

/// The file of the admin that lists the system collections.
pub const LIST: &str = "admin/src/features/activity/pages/activity/system.rs";

/// The one folder and the two files whose calls may give the name in a variable: the item services, where it is a collection of the project,
/// and `Audit::new_item` and `audit_of`, which pass on the name their caller gives.
const VARIABLES: [&str; 3] = [
    "crates/services/src/items/",
    "crates/services/src/shared/crud.rs",
    "crates/core/src/activity/audit.rs",
];

/// A collection name in a call of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logged {
    /// `path:line`.
    pub at: String,
    /// The name, or why it cannot be read.
    pub name: Result<String, String>,
}

/// The names of the `SYSTEM` list in the text of [`LIST`]: the first text of each entry (the second is its message).
pub fn listed(text: &str) -> BTreeSet<String> {
    let list = text
        .split_once("const SYSTEM")
        .map_or("", |(_, after)| after);
    let list = list.split_once("];").map_or(list, |(entries, _)| entries);
    rust_strings(list)
        .iter()
        .step_by(2)
        .map(|(_, name)| name.trim_matches('"').to_string())
        .collect()
}

/// The arguments at the start of `rest`, which follows an open bracket, up to the bracket that closes it.
pub(crate) fn arguments(rest: &str) -> Vec<&str> {
    let (mut depth, mut start, mut quoted, mut found) = (0usize, 0, false, vec![]);
    for (at, c) in rest.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => {
                found.push(rest[start..at].trim());
                break;
            }
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                found.push(rest[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    found
}

/// The text of the constant `name` of the file `code`.
fn constant(code: &str, name: &str) -> Option<String> {
    let (_, after) = code.split_once(&format!("const {name}: &str = \""))?;
    after.split_once('"').map(|(value, _)| value.to_string())
}

/// The fixed collection name `argument` stands for; `None` for a variable.
fn fixed(code: &str, argument: &str) -> Option<Result<String, String>> {
    if let Some(text) = argument.strip_prefix('"') {
        return Some(Ok(text.trim_end_matches('"').to_string()));
    }
    let name = argument.rsplit("::").next().unwrap_or_default();
    let is_constant = name.starts_with(|c: char| c.is_ascii_uppercase())
        && !name.contains(|c: char| c.is_ascii_lowercase());
    is_constant.then(|| {
        constant(code, name).ok_or_else(|| format!("`{argument}` is not a constant of this file"))
    })
}

/// The collection argument of each call that makes an activity entry in `code`, with the place of the call.
fn collections(code: &str) -> Vec<(usize, &str)> {
    let calls = |mark: &'static str| {
        code.match_indices(mark)
            .map(move |(at, _)| (at, arguments(&code[at + mark.len()..])))
    };
    let mut found: Vec<(usize, &str)> = calls("Audit::new(")
        .chain(calls("Audit::new_item("))
        .filter_map(|(at, args)| Some((at, *args.get(2)?)))
        .collect();
    found.extend(calls(".audit_of(").filter_map(|(at, args)| {
        let names = *args.get(1)?;
        let in_tuple = names.strip_prefix('(').map(arguments);
        Some((
            at,
            in_tuple.and_then(|n| n.get(1).copied()).unwrap_or(names),
        ))
    }));
    found.sort_unstable();
    found
}

/// Every collection name the production code of `sources` gives the activity log as fixed text, and each name that cannot be read.
pub fn logged(sources: &[(String, String)]) -> Vec<Logged> {
    let tests = test_only(sources);
    let mut found = vec![];
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with("crates/") && scanned(p, &tests, &[]))
    {
        let code = without_rust_comments(&production(text));
        for (at, argument) in collections(&code) {
            let name = match fixed(&code, argument) {
                Some(name) => name,
                None if VARIABLES.iter().any(|v| path.starts_with(v)) => continue,
                None => Err(format!(
                    "`{argument}` is not fixed text: write the name, or a constant of this file"
                )),
            };
            let line = code[..at].matches('\n').count() + 1;
            found.push(Logged {
                at: format!("{path}:{line}"),
                name,
            });
        }
    }
    found
}

/// What is wrong: each fixed name of `sources` that [`LIST`] lacks, and each one that cannot be read.
pub fn unlisted(sources: &[(String, String)]) -> Vec<String> {
    let list = sources.iter().find(|(path, _)| path == LIST);
    let known = list.map_or_else(BTreeSet::new, |(_, text)| listed(text));
    logged(sources)
        .into_iter()
        .filter_map(|l| match l.name {
            Ok(name) if known.contains(&name) => None,
            Ok(name) => Some(format!("{}: \"{name}\" is not in SYSTEM of {LIST}", l.at)),
            Err(why) => Some(format!("{}: {why}", l.at)),
        })
        .collect()
}
