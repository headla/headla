//! The rule of issue #233: the admin reads no JSON by key. A `serde_json::Value` is read as a shape of `headla-wire` (an answer, a
//! body, a problem) or, for the options of a control or a format, through `util::options::read`, which reads them as the struct the
//! entry declares. Two things are found here in code that ships (a test may still index a value):
//!
//! - `key_reads`: a `value["key"]` in brackets;
//! - `method_reads`: a `.get("key")` or a `member(` call, the other ways to read a member of a `Value` by its name. These also
//!   match a map that is not a `Value` (headers, catalogues), and a document that has no shape by design (the filter language, the
//!   items of any collection), so a file that holds one of those is listed in [`DOCUMENTS`] with its reason; a listed file that no
//!   longer reads one is refused, so the list cannot go stale.

/// The text of a file before its test module (`#[cfg(test)]` and then, past any other attributes, an inline `mod name {`): what ships.
/// A `#[cfg(test)]` on a single item, or on a `mod name;` declaration (the module lives in another file), does not end it.
fn shipped(text: &str) -> &str {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.trim() == "#[cfg(test)]" {
            let rest = text[at + line.len()..].lines();
            let next = rest.map(str::trim_start).find(|l| !l.starts_with("#["));
            if next.is_some_and(is_inline_module) {
                return &text[..at];
            }
        }
        at += line.len();
    }
    text
}

/// Is `line` the start of a module written out in this file (`mod tests {`, or a whole module on one line), and not a declaration (`mod tests;`)?
fn is_inline_module(line: &str) -> bool {
    let line = match line.strip_prefix("pub") {
        Some(rest) => match rest.strip_prefix('(') {
            Some(scope) => scope.split_once(") ").map_or(line, |(_, after)| after),
            None => rest.trim_start(),
        },
        None => line,
    };
    line.starts_with("mod ") && !line.trim_end().ends_with(';')
}

/// Does `line` index something with a text in brackets (`value["key"]`, `&body["data"]`)? A list written out (`["a", "b"]`,
/// `&["a"]`, `vec!["a"]`) follows no name and is not one.
fn indexes_by_text(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.iter().enumerate().any(|(at, &b)| {
        if b != b'[' || at == 0 || line[..at].ends_with("vec!") {
            return false;
        }
        let after_a_value =
            matches!(bytes[at - 1], b')' | b']' | b'_' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9');
        after_a_value
            && line[at + 1..]
                .trim_start()
                .strip_prefix('"')
                .and_then(|rest| rest.split_once('"'))
                .is_some_and(|(_, tail)| tail.trim_start().starts_with(']'))
    })
}

/// `(path, line)` for every line of shipped code (comment lines do not count) that `reads` says reads a member by name.
fn hits(sources: &[(String, String)], reads: fn(&str) -> bool) -> Vec<(String, usize)> {
    sources
        .iter()
        .flat_map(|(path, text)| {
            shipped(text)
                .lines()
                .enumerate()
                .filter(|(_, l)| !l.trim_start().starts_with("//") && reads(l))
                .map(move |(at, _)| (path.clone(), at + 1))
        })
        .collect()
}

/// `path:line` for every line of shipped admin code that reads a value by a key in brackets.
pub fn key_reads(sources: &[(String, String)]) -> Vec<String> {
    hits(sources, indexes_by_text)
        .into_iter()
        .map(|(path, at)| format!("{path}:{at}"))
        .collect()
}

/// Files that read a member by its name on purpose: each has the reason. A document with no shape of `headla-wire` (the items of any
/// collection are what their collection says, a filter is a language) or a map that is no `Value`.
pub const DOCUMENTS: [(&str, &str); 13] = [
    (
        "pages/roles/rule.rs",
        "the rule of a role is the filter language, not a shape",
    ),
    (
        "pages/content/filters.rs",
        "a filter is the filter language, not a shape",
    ),
    (
        "pages/activity/rename.rs",
        "the sides of an activity entry are the item as it was",
    ),
    (
        "pages/activity/details.rs",
        "the sides of an activity entry are the item as it was",
    ),
    ("model/id_types/mod.rs", "a map of id types, not a `Value`"),
    (
        "pages/model/transfer.rs",
        "a file the person chose, checked before it is sent",
    ),
    ("presentation/sample.rs", "a sample item of any collection"),
    (
        "versions/schedule.rs",
        "the changes of a version are the fields of any collection",
    ),
    ("api/binary.rs", "the headers of a response, not a `Value`"),
    (
        "formats/thumbnail.rs",
        "the file object of an item of any collection",
    ),
    (
        "formats/related_item_title.rs",
        "the related item of any collection",
    ),
    (
        "pages/item/problems.rs",
        "the text of the form by field, a map, not a `Value`",
    ),
    (
        "pages/item/rows.rs",
        "the text of the form by field, a map, not a `Value`",
    ),
];

/// Does `line` read a member by name with `.get("…")` or `member(`?
fn reads_by_method(line: &str) -> bool {
    let call = |pattern: &str| {
        line.match_indices(pattern)
            .any(|(at, _)| !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
    };
    line.contains(".get(\"") || call("member(")
}

/// `path:line` for every line of shipped admin code that reads a member with `.get("…")` or `member(`, in a file that is not in
/// [`DOCUMENTS`].
pub fn method_reads(sources: &[(String, String)]) -> Vec<String> {
    hits(sources, reads_by_method)
        .into_iter()
        .filter(|(path, _)| !DOCUMENTS.iter().any(|(listed, _)| path.ends_with(listed)))
        .map(|(path, at)| format!("{path}:{at}"))
        .collect()
}

/// The files of [`DOCUMENTS`] that no longer read a member by name.
pub fn stale_documents(sources: &[(String, String)]) -> Vec<&'static str> {
    let hit = hits(sources, reads_by_method);
    DOCUMENTS
        .iter()
        .map(|(listed, _)| *listed)
        .filter(|listed| !hit.iter().any(|(path, _)| path.ends_with(listed)))
        .collect()
}
