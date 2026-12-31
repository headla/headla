//! Issue #1705: a refusal repeats at most 64 characters of a text the client sent. A body may have 10 MB, so a message that puts a name
//! or a value of it in quotes by itself can be nearly as large. The rule reads every `format!` of the layers that write refusals: a value
//! in quotes (`"`, `` ` ``, `'` or `{name:?}`, also in a raw string), and one without quotes in a constructor of `ApiError` or
//! `FieldError`, goes through `headla_core::items::told`, is a constant, a count or the id of a registry entry, or stands in the list
//! [`known`] with the function it is said in and the reason why it is short or never sent (issue #1794). A value without quotes in a
//! message that is made before the constructor is not seen: write a sent text in quotes.

mod messages;

use crate::gated_code::{production, scanned, test_only};
use messages::messages;

/// The crates that write what a refusal says.
const LAYERS: [&str; 5] = [
    "crates/core/src/",
    "crates/db/src/",
    "crates/services/src/",
    "crates/api/src/",
    "crates/access/src/",
];

/// The fakes and helpers of tests.
const FAKES: &str = "crates/services/src/testing/";

/// The list of the values that a message may quote as they are (`crates/arch/sent-texts-known.txt`).
pub fn known() -> String {
    let file =
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("sent-texts-known.txt");
    std::fs::read_to_string(file).unwrap_or_default()
}

/// An entry of such a list: a file, a function of it and a value.
type Entry<'a> = (&'a str, &'a str, &'a str);

/// The entries of such a list; a line without a file, a function, a value or a reason is the error.
fn entries(list: &str) -> Result<Vec<Entry<'_>>, String> {
    let mut all = vec![];
    for line in list
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let entry = line
            .rsplit_once(" # ")
            .and_then(|(e, _)| e.split_once(": "))
            .and_then(|(place, values)| Some((place.split_once(' ')?, values)));
        let ((path, function), values) =
            entry.ok_or_else(|| format!("no `<file> <function>: <value> # <reason>`: {line}"))?;
        all.extend(values.split(" | ").map(|v| (path, function, v)));
    }
    Ok(all)
}

/// The functions that cut what they are given.
const CUTS: [&str; 3] = ["told", "told_each", "told_names"];

/// Is `value` cut by one of [`CUTS`], a constant (`ID`, `offset::KEY`), a count (`all.len()`) or the id of an entry of a registry
/// (`control.id()`)?
fn is_short(value: &str) -> bool {
    let last = |path: &str| path.rsplit("::").next().unwrap_or_default().to_string();
    let constant = last(value);
    let cut = value
        .split_once('(')
        .is_some_and(|(called, _)| CUTS.contains(&last(called).as_str()));
    let short = [".id()", ".api_name()", ".len()"];
    let short = short.iter().any(|e| value.ends_with(e));
    cut || short || constant.chars().all(|c| c.is_ascii_uppercase() || c == '_')
}

/// `path:line: value` of every value of `sources` that a message repeats by itself, and `path function: value is not there` for an entry
/// of the list `known` that no message of the function needs.
pub fn sent_by_themselves(sources: &[(String, String)], known: &str) -> Vec<String> {
    let listed = match entries(known) {
        Ok(listed) => listed,
        Err(wrong) => return vec![wrong],
    };
    let tests = test_only(sources);
    let (mut unused, mut found) = (listed.clone(), vec![]);
    for (path, text) in sources {
        let read = LAYERS.iter().any(|l| path.starts_with(l)) && !path.starts_with(FAKES);
        if !read || path.ends_with("_tests.rs") || !scanned(path, &tests, &[]) {
            continue;
        }
        for message in messages(&production(text)) {
            for value in message.repeated().iter().filter(|v| !is_short(v)) {
                let entry = (path.as_str(), message.function.as_str(), value.as_str());
                unused.retain(|u| *u != entry);
                if !listed.contains(&entry) {
                    found.push(format!("{path}:{}: {value}", message.line));
                }
            }
        }
    }
    let gone = |(path, function, value): &Entry| format!("{path} {function}: {value} is not there");
    found.extend(unused.iter().map(gone));
    found
}

#[cfg(test)]
#[path = "sent_texts_tests.rs"]
mod tests;
