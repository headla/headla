//! The search language of a collection (issue #293): the PostgreSQL text search configuration its long texts are read in, for the
//! `tsvector` of each long text, its GIN index and every query of the search (PostgreSQL 16 documentation, chapter 12 "Full Text
//! Search", 12.6 "Dictionaries" and 12.7 "Configuration Example"). `simple` lower-cases the words and keeps every one, in any language;
//! `english` also reduces them to their stems, so "run" finds "running". The name is written into the SQL (an index is used only when the
//! query names the same constant configuration), so it is checked here as a plain name first, and the database checks that the
//! configuration exists (`pg_ts_config`) when a collection is saved.

use crate::error::{ApiError, ApiResult};

/// The language of a collection that has not chosen one.
pub const DEFAULT: &str = "simple";

/// The text search configurations of PostgreSQL 16 (`pg_catalog`) that the admin offers, `simple` first.
pub const OFFERED: [&str; 29] = [
    "simple",
    "arabic",
    "armenian",
    "basque",
    "catalan",
    "danish",
    "dutch",
    "english",
    "finnish",
    "french",
    "german",
    "greek",
    "hindi",
    "hungarian",
    "indonesian",
    "irish",
    "italian",
    "lithuanian",
    "nepali",
    "norwegian",
    "portuguese",
    "romanian",
    "russian",
    "serbian",
    "spanish",
    "swedish",
    "tamil",
    "turkish",
    "yiddish",
];

/// Is `name` a plain configuration name: 1 to 63 small letters, digits and underscores, starting with a letter? Only such a name is
/// ever written into SQL.
fn plain(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && name.len() <= 63
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The language a request asks for, checked: trimmed, empty is [`DEFAULT`]; anything but a plain name is refused under
/// `search_language`. Whether PostgreSQL has the configuration is checked by the database when the collection is saved.
pub fn checked(name: &str) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Ok(DEFAULT.into());
    }
    if plain(name) {
        Ok(name.to_string())
    } else {
        Err(ApiError::field(
            "search_language",
            "A search language is the name of a text search configuration, such as \"english\".",
        ))
    }
}

/// The language as it is written into SQL: `name` when it is a plain name, else [`DEFAULT`] (a collection made in code, or a stored
/// value that was never checked, still searches safely).
pub fn or_default(name: &str) -> &str {
    if plain(name) {
        name
    } else {
        DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_configuration_name_is_kept_and_empty_is_simple() {
        assert_eq!(checked("english").ok().as_deref(), Some("english"));
        assert_eq!(checked("  german ").ok().as_deref(), Some("german"));
        assert_eq!(checked("my_lang2").ok().as_deref(), Some("my_lang2"));
        assert_eq!(checked("").ok().as_deref(), Some("simple"));
        assert_eq!(checked("   ").ok().as_deref(), Some("simple"));
    }

    #[test]
    fn a_name_that_is_not_plain_is_refused_and_never_reaches_the_sql() {
        let long = "a".repeat(64);
        for bad in [
            "English",
            "english'",
            "english'::regconfig; DROP TABLE x; --",
            "pg_catalog.english",
            "2english",
            "_english",
            "eng lish",
            "engl\u{e4}sh",
            long.as_str(),
        ] {
            let refused = checked(bad);
            assert!(refused.is_err(), "{bad:?} is refused");
            assert_eq!(or_default(bad), "simple", "{bad:?} is searched as simple");
        }
        assert_eq!(or_default(&"a".repeat(63)).len(), 63);
        assert_eq!(or_default("english"), "english");
        assert_eq!(or_default(""), "simple");
    }

    #[test]
    fn the_offered_languages_are_plain_distinct_and_start_with_simple() {
        assert_eq!(OFFERED[0], DEFAULT);
        assert!(OFFERED.iter().all(|l| plain(l)));
        let mut sorted = OFFERED[1..].to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, OFFERED[1..], "the rest in order, each once");
        assert!(OFFERED.contains(&"english"));
    }
}
