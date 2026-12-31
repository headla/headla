//! What a collection calls one of its items and several of them (issue #316): the words of the content ("article", "articles") in the buttons,
//! titles and messages, with the word for "item" only when the collection does not say. The name a project writes is used as it is; only the
//! first letter changes, to fit the place in the sentence.

use super::CollectionInfo;
use crate::i18n::{isolate, t};

/// The name in the middle of a sentence ("New article"): the first letter small, unless the name is written with other capitals
/// ("FAQ", "Blog Post") — those are kept as they were typed.
pub fn in_sentence(name: &str) -> String {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if chars.clone().any(char::is_uppercase) {
        name.to_string()
    } else {
        first.to_lowercase().chain(chars).collect()
    }
}

/// The name where a sentence starts ("Article saved"): the first letter capital.
pub fn sentence_start(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What the admin calls a collection that has no label: the name Headla gives its own `files` collection in the language of the admin
/// (issue #995), else the key written as words (a collection a person made keeps the name they gave it).
pub fn built_in_title(key: &str) -> String {
    match key {
        headla_core::files::COLLECTION => t!("files-collection-name").to_string(),
        _ => headla_core::title_case(key),
    }
}

/// The key of the demo's own collection of settings (`crates/services/src/system/seed`). The demo labels it with the words of its key, and that
/// label is shown in the language of the admin; the same key with no label keeps the words of the key (issue #1324).
const DEMO_SETTINGS: &str = "site_settings";

/// The label of the collection `key` as the admin shows it: the one of the demo's own collection in the language of the admin, any other
/// label as it was written (a person may call another collection "Site settings").
pub fn label_shown(key: &str, label: &str) -> String {
    if key == DEMO_SETTINGS && label == headla_core::title_case(key) {
        t!("files-site-settings-collection-name").to_string()
    } else {
        label.to_string()
    }
}

impl CollectionInfo {
    /// What one item is called in the middle of a sentence: the name of the collection, else the word for "item". The name is set apart
    /// from the words around it (`isolate`), so a Latin name does not mix with Arabic words in any sentence that takes it (issue #1324).
    pub fn one(&self) -> String {
        match self.singular.trim() {
            "" => t!("items-content-noun-item").to_string(),
            name => isolate(&in_sentence(name)),
        }
    }

    /// What several items are called in the middle of a sentence, set apart like `one`.
    pub fn many(&self) -> String {
        match self.plural.trim() {
            "" => t!("items-content-nouns-items").to_string(),
            name => isolate(&in_sentence(name)),
        }
    }

    /// What one item is called where a sentence starts ("Article"), set apart like `one`.
    pub fn one_start(&self) -> String {
        match self.singular.trim() {
            "" => sentence_start(&t!("items-content-noun-item")),
            name => isolate(&sentence_start(&in_sentence(name))),
        }
    }

    /// What one item is called with no marks around it: a placeholder of an input, not a sentence.
    pub fn one_plain(&self) -> String {
        match self.singular.trim() {
            "" => t!("items-content-noun-item").to_string(),
            name => in_sentence(name),
        }
    }

    /// What several items are called with no marks around it.
    pub fn many_plain(&self) -> String {
        match self.plural.trim() {
            "" => t!("items-content-nouns-items").to_string(),
            name => in_sentence(name),
        }
    }
}
