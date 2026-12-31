//! The search language of a collection in its settings (issue #293): the text search configurations the server offers
//! (`headla_core::search::language::OFFERED`), each with its name in the language of the admin, and a language a project set some other
//! way shown by its own name, so the select never shows an unknown value. `simple`, the default, is the select's empty option: it
//! is listed and shown like every other language, and the select has no clear button (review of #293).

use crate::i18n::{key, text};
use headla_core::search::language::{DEFAULT, OFFERED};

/// The name of each offered language, in the order of `OFFERED`. The macro marks each key as used for `crates/arch/tests/messages.rs`.
const NAMES: [(&str, &str); 29] = [
    ("simple", key!("model-model-search-language-simple")),
    ("arabic", key!("model-model-search-language-arabic")),
    ("armenian", key!("model-model-search-language-armenian")),
    ("basque", key!("model-model-search-language-basque")),
    ("catalan", key!("model-model-search-language-catalan")),
    ("danish", key!("model-model-search-language-danish")),
    ("dutch", key!("model-model-search-language-dutch")),
    ("english", key!("model-model-search-language-english")),
    ("finnish", key!("model-model-search-language-finnish")),
    ("french", key!("model-model-search-language-french")),
    ("german", key!("model-model-search-language-german")),
    ("greek", key!("model-model-search-language-greek")),
    ("hindi", key!("model-model-search-language-hindi")),
    ("hungarian", key!("model-model-search-language-hungarian")),
    ("indonesian", key!("model-model-search-language-indonesian")),
    ("irish", key!("model-model-search-language-irish")),
    ("italian", key!("model-model-search-language-italian")),
    ("lithuanian", key!("model-model-search-language-lithuanian")),
    ("nepali", key!("model-model-search-language-nepali")),
    ("norwegian", key!("model-model-search-language-norwegian")),
    ("portuguese", key!("model-model-search-language-portuguese")),
    ("romanian", key!("model-model-search-language-romanian")),
    ("russian", key!("model-model-search-language-russian")),
    ("serbian", key!("model-model-search-language-serbian")),
    ("spanish", key!("model-model-search-language-spanish")),
    ("swedish", key!("model-model-search-language-swedish")),
    ("tamil", key!("model-model-search-language-tamil")),
    ("turkish", key!("model-model-search-language-turkish")),
    ("yiddish", key!("model-model-search-language-yiddish")),
];

/// The choices of the select: every offered language (`simple` as the empty option), and `current` too when it is not one of them.
pub fn options(current: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = NAMES
        .iter()
        .map(|(id, k)| (chosen(id), text(k, &[])))
        .collect();
    if !current.is_empty() && !OFFERED.contains(&current) {
        out.push((current.to_string(), current.to_string()));
    }
    out
}

/// What the admin calls the language `id`: its name when it is offered, the id itself when it was set some other way, and the name of
/// `simple` when there is none.
pub fn name(id: &str) -> String {
    let id = if id.is_empty() { DEFAULT } else { id };
    NAMES
        .iter()
        .find(|(n, _)| *n == id)
        .map_or(id.to_string(), |(_, k)| text(k, &[]))
}

/// The value the select starts at: the collection's language, or empty (the default, `simple`) when it has none or `simple`.
pub fn chosen(current: &str) -> String {
    if current == DEFAULT {
        String::new()
    } else {
        current.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_offered_language_has_a_name_in_the_same_order() {
        let ids: Vec<&str> = NAMES.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, OFFERED);
        let all = options("english");
        assert_eq!(all.len(), OFFERED.len());
        assert_eq!(all[7], ("english".to_string(), "English".to_string()));
        assert_eq!(
            all[0],
            (String::new(), "Any language (whole words)".to_string()),
            "the default is the empty option"
        );
        assert!(all
            .iter()
            .all(|(id, name)| !name.is_empty() && !name.starts_with("model-") && name != id));
    }

    #[test]
    fn a_language_set_another_way_is_offered_by_its_own_name_and_none_is_simple() {
        let all = options("my_words");
        assert_eq!(
            all.last(),
            Some(&("my_words".to_string(), "my_words".to_string()))
        );
        assert_eq!(options("").len(), OFFERED.len());
        assert_eq!(
            (chosen(""), chosen("simple"), chosen("german")),
            (String::new(), String::new(), "german".to_string())
        );
        assert_eq!(
            (name("german"), name("my_words")),
            ("German".to_string(), "my_words".to_string())
        );
        assert_eq!(name(""), "Any language (whole words)");
        assert_eq!(name("simple"), "Any language (whole words)");
    }
}
