//! Message rules: every visible text of the admin goes through `t!("key")`, every key used is in the English
//! catalogue `admin/locales/en.ftl`, every key of that file is used, and no other language has a key that
//! English does not have.

use std::collections::BTreeSet;

/// The keys of a Fluent file: a line that starts in the first column and has `key = text`.
pub fn catalogue_keys(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|l| !l.starts_with([' ', '\t', '#']))
        .filter_map(|l| l.split_once('='))
        .map(|(key, _)| key.trim().to_string())
        .filter(|key| !key.is_empty())
        .collect()
}

/// The keys written as `t!("key"`, `t!("key", name = value)` or `key!("key")` (a key looked up later, in a table of labels) in the
/// code of the admin, and the prefixes written as `key_prefix!("users-account-font-")` (the keys of a list that comes from the core,
/// one per word: the prefix and the word, looked up by `i18n::text`), with the file that uses each. Comments and the file that defines the macros are skipped.
pub fn keys_used(sources: &[(String, String)]) -> Vec<(String, String)> {
    let mut found = vec![];
    for (path, text) in sources {
        if !path.starts_with("admin/src/") || path.starts_with("admin/src/i18n/macros") {
            continue;
        }
        let code: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for (at, mark) in code
            .match_indices("t!(")
            .chain(code.match_indices("key!("))
            .chain(code.match_indices("key_prefix!("))
        {
            let before = code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let rest = code[at + mark.len()..].trim_start();
            if let Some(key) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
                found.push((key.to_string(), path.clone()));
            }
        }
    }
    found
}

/// What is wrong: a key used that English lacks, a key of English that nothing uses, a key of another
/// language that English lacks. `others` is (path, text) of each other `.ftl` file.
pub fn problems(
    english: &str,
    used: &[(String, String)],
    others: &[(String, String)],
) -> Vec<String> {
    let have = catalogue_keys(english);
    let used_keys: BTreeSet<&str> = used.iter().map(|(k, _)| k.as_str()).collect();
    let mut out = vec![];
    let prefixes: Vec<&str> = used_keys
        .iter()
        .copied()
        .filter(|k| k.ends_with('-'))
        .collect();
    for (key, path) in used {
        if key.ends_with('-') {
            // A prefix must start at least one key of en.ftl, or the options it builds would show raw keys.
            if !have.iter().any(|h| h.starts_with(key.as_str())) {
                out.push(format!("{path}: prefix \"{key}\" starts no key of en.ftl"));
            }
        } else if !have.contains(key) {
            out.push(format!("{path}: t!(\"{key}\") is not in en.ftl"));
        }
    }
    for key in &have {
        if !used_keys.contains(key.as_str()) && !prefixes.iter().any(|p| key.starts_with(p)) {
            out.push(format!("en.ftl: `{key}` is not used by any t!"));
        }
    }
    for (path, text) in others {
        for key in catalogue_keys(text).difference(&have) {
            out.push(format!("{path}: `{key}` is not in en.ftl"));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The keys of English that another language does not have: a language that lacks a message shows the English one, so this is a gap in the
/// translation, and the build fails for it (every language of the admin is complete). `others` is (path, text) of each other `.ftl` file.
pub fn untranslated(english: &str, others: &[(String, String)]) -> Vec<String> {
    let have = catalogue_keys(english);
    let mut out = vec![];
    for (path, text) in others {
        let theirs = catalogue_keys(text);
        for key in have.difference(&theirs) {
            out.push(format!("{path}: `{key}` is not translated"));
        }
    }
    out.sort();
    out
}
