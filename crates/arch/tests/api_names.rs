//! Headla's own names in the API (issue #226): the short forms of the filter operators, the old names of the counts and of the model
//! export, and the old wording of two messages are written nowhere: not in code, docs, OpenAPI, recorded answers or tests. Headla is
//! not released, so there is no alias for any of them. The spellings are built from pieces here so this file does not write them.

use headla_arch::source_scan;
use source_scan::root;
use std::fs;
use std::path::PathBuf;

/// The old operator ids: a prefix and a rest, put together.
fn operators() -> Vec<String> {
    [
        ("n", "in"),
        ("", "null"),
        ("n", "null"),
        ("", "empty"),
        ("n", "empty"),
        ("n", "between"),
        ("n", "contains"),
        ("i", "contains"),
        ("n", "icontains"),
        ("i", "starts_with"),
        ("n", "starts_with"),
        ("i", "ends_with"),
        ("n", "ends_with"),
        ("i", "eq"),
        ("n", "ieq"),
    ]
    .iter()
    .map(|(prefix, rest)| format!("_{prefix}{rest}"))
    .collect()
}

/// Other old spellings, as plain text to find.
fn words() -> Vec<String> {
    vec![
        ["total", "count"].join("_"),
        ["filter", "count"].join("_"),
        ["schema", "snapshot"].join("/"),
        format!("You don't have permission {}", "to access this"),
    ]
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Does the text hold `word` as a whole word (not inside a longer name)?
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(is_name_char) && !after.is_some_and(is_name_char)
    })
}

/// The old wording of the message that a collection is not there: `Collection "{x}" doesn't exist` with a placeholder.
fn old_collection_message(line: &str) -> bool {
    line.contains("Collection") && line.contains("doesn't exist") && line.contains('{')
}

/// The lines of the text that write an old spelling.
fn old_spellings(text: &str) -> Vec<String> {
    let (operators, words) = (operators(), words());
    text.lines()
        .filter(|line| {
            operators.iter().any(|o| has_word(line, o))
                || words.iter().any(|w| line.contains(w.as_str()))
                || old_collection_message(line)
        })
        .map(|l| l.chars().take(120).collect())
        .collect()
}

/// The files of the repository (see `source_scan::tracked_paths`).
fn files() -> Vec<PathBuf> {
    source_scan::tracked_paths()
}

#[test]
fn no_old_spelling_of_the_api_is_written_anywhere() {
    let own = root()
        .join("crates/arch/tests/api_names.rs")
        .canonicalize()
        .ok();
    let mut hits = vec![];
    for path in files() {
        if path.canonicalize().ok() == own {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for line in old_spellings(&text) {
            hits.push(format!(
                "{}: {line}",
                path.strip_prefix(root()).unwrap_or(&path).display()
            ));
        }
    }
    assert_eq!(hits, Vec::<String>::new());
    // Nor is any of them an operator: there is no alias (moved here from the operator registry's tests, issue #533).
    let registry = headla_core::items::operators::shared();
    for old in operators() {
        assert!(registry.get(&old).is_none(), "{old} is not an operator");
    }
}

#[test]
fn the_search_finds_an_old_spelling_and_leaves_the_new_names_alone() {
    let old = format!("filter[a][_{}{}]=x", "n", "in");
    assert_eq!(old_spellings(&old).len(), 1);
    assert_eq!(
        old_spellings("filter[a][_in]=x").len(),
        0,
        "the plain operators stay"
    );
    assert_eq!(
        old_spellings("filter[a][_not_in_list]=x").len(),
        0,
        "a longer name is not the old one"
    );
    let count = ["meta=total", "count"].join("_");
    assert_eq!(old_spellings(&count).len(), 1);
    for fine in [
        "filter[a][_not_in]=x",
        "_is_null",
        "_is_empty",
        "_contains_any_case",
        "_neq",
        "is_null()",
        "/model/export",
        "Your role can't do this.",
        "There is no collection called \"x\".",
    ] {
        assert_eq!(old_spellings(fine), Vec::<String>::new(), "{fine}");
    }
    let message = format!("Collection \\\"{{}}\\\" {}", "doesn't exist.");
    assert_eq!(old_spellings(&message).len(), 1);
    assert_eq!(
        old_spellings("Role \"x\" doesn't exist.").len(),
        0,
        "only the collection message changed"
    );
}
