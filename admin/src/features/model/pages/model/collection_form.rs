//! The form of a new collection, as pure code (issue #281): the key a label gives, and what is wrong with the label and the key as they are
//! typed, so the form can say it at the field and keep Create disabled until nothing is wrong.

use crate::i18n::{isolate, t};
use headla_core::model::{system::is_reserved, valid_identifier, MAX_KEY_LEN};
use headla_core::presentation::slug::slugify;

/// The key a label gives: lower case, accents written without them, words joined by underscores, starting with a letter ("Blog posts" is
/// `blog_posts`, "2024 news" is `news`).
pub fn key_of(label: &str) -> String {
    let words = slugify(label).replace('-', "_");
    let key = words.trim_start_matches(|c: char| !c.is_ascii_lowercase());
    key.chars().take(MAX_KEY_LEN).collect()
}

/// What is wrong with the key now: a message (none: the key is right).
pub fn key_problem(key: &str, taken: &[String]) -> Option<String> {
    if key.is_empty() {
        return Some(t!("model-model-key-needed"));
    }
    if !valid_identifier(key) {
        return Some(t!("model-model-key-form", most = MAX_KEY_LEN));
    }
    if is_reserved(key) || taken.iter().any(|k| k == key) {
        return Some(t!("model-model-key-taken", key = isolate(key)));
    }
    None
}

/// What is wrong with the label (at most 100 characters, as the API takes it).
pub fn label_problem(label: &str) -> Option<String> {
    (label.chars().count() > 100).then(|| t!("model-model-label-too-long"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_gives_a_key_that_starts_with_a_letter() {
        assert_eq!(key_of("Blog posts"), "blog_posts");
        assert_eq!(key_of("Ünïcode  News!"), "unicode_news");
        assert_eq!(key_of("2024 news"), "news");
        assert_eq!(key_of("123"), "");
        assert_eq!(key_of(""), "");
        assert_eq!(key_of(&"a".repeat(200)), "a".repeat(63));
    }

    #[test]
    fn the_key_is_needed_and_has_a_form_and_is_not_taken() {
        let taken = vec!["posts".to_string()];
        assert!(key_problem("", &taken).is_some_and(|m| m.contains("label or a key")));
        for bad in ["Posts", "my posts", "1st", "a-b", &"a".repeat(64)] {
            assert!(
                key_problem(bad, &taken).is_some_and(|m| m.contains("lowercase")),
                "{bad}"
            );
        }
        assert!(key_problem("posts", &taken)
            .is_some_and(|m| m.contains("already") && m.contains(isolate("posts").as_str())));
        for kept in ["headla_users", "files", "webhooks"] {
            assert!(
                key_problem(kept, &taken).is_some_and(|m| m.contains("kept for the system")),
                "{kept}"
            );
        }
        assert_eq!(key_problem("news", &taken), None);
        assert_eq!(key_problem(&"a".repeat(63), &taken), None);
        assert_eq!(key_problem("news_2024", &taken), None);
    }

    #[test]
    fn a_label_is_not_needed_but_is_not_endless() {
        assert_eq!(label_problem(""), None);
        assert_eq!(label_problem("Blog posts"), None);
        assert!(label_problem(&"x".repeat(101)).is_some());
    }
}
