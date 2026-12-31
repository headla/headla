//! The words the admin uses for a collection: its name, and the names of one item and of several.

use super::*;

// The closest test is `an_item_is_labelled_by_its_title_field_or_its_first_short_text_or_its_key` in `schema_tests.rs`; it cannot be extended because it is about the
// label of one item, and this is about the words for an item and for several (issue #316).
#[test]
fn the_names_of_a_collection_fit_their_place_in_a_sentence_and_the_word_item_is_the_fallback() {
    let named = |one: &str, many: &str| CollectionInfo {
        singular: one.into(),
        plural: many.into(),
        ..CollectionInfo::default()
    };
    let articles = named("Article", "Articles");
    assert_eq!(
        (articles.one(), articles.many(), articles.one_start()),
        ("article".into(), "articles".into(), "Article".into())
    );
    // Other capitals are the project's own: an acronym is not made small.
    assert_eq!(
        (named("FAQ", "").one(), named("Blog Post", "").one()),
        ("FAQ".into(), "Blog Post".into())
    );
    let plain = named("  ", "");
    assert_eq!(
        (plain.one(), plain.many(), plain.one_start()),
        ("item".into(), "items".into(), "Item".into())
    );
}

// Issue #995: the collection Headla makes itself follows the reader's language until a person gives it a label of their own.
// The closest test is `a_collection_is_read_with_its_label_and_title_field` in `schema_tests.rs`; it cannot be extended because it
// sets one language and one collection, and this one changes the language of the whole test thread.
#[test]
fn the_files_collection_is_named_in_the_language_of_the_admin_until_it_is_labelled() {
    let files = |label: &str| CollectionInfo {
        name: "files".into(),
        label: label.into(),
        ..CollectionInfo::from_wire(&Collection::default())
    };
    for (tag, name) in [("en", "Files"), ("ar", "الملفات")] {
        crate::i18n::set_language(tag);
        assert_eq!(files("").title(), name, "{tag}");
        assert_eq!(files("Library").title(), "Library", "a label is theirs");
    }
    // The demo's own collection says its label in the data (issue #1324); the admin shows it in its language. Another label is still theirs.
    for (tag, name) in [("en", "Site settings"), ("ar", "إعدادات الموقع")] {
        crate::i18n::set_language(tag);
        let own = CollectionInfo {
            name: "site_settings".into(),
            label: "Site settings".into(),
            ..files("")
        };
        assert_eq!(own.title(), name, "{tag}");
        assert_eq!(
            CollectionInfo {
                label: "Pages".into(),
                ..own
            }
            .title(),
            "Pages"
        );
    }
    // Another collection that a person called "Site settings" keeps the words they wrote, in every language.
    for tag in ["en", "ar"] {
        crate::i18n::set_language(tag);
        let prefs = CollectionInfo {
            name: "prefs".into(),
            ..files("Site settings")
        };
        assert_eq!(prefs.title(), "Site settings", "{tag}: the label is theirs");
    }
    crate::i18n::set_language("ar");
    // A project's own collection with that key and no label keeps the words of its key, in every language.
    let mine = CollectionInfo {
        name: "site_settings".into(),
        ..files("")
    };
    assert_eq!(
        mine.title(),
        "Site settings",
        "a collection a person made keeps its words"
    );
    crate::i18n::set_language("en");
}

// The closest test is the one above (the names in a sentence); it cannot be extended because it runs in English only, and this reads the names in the
// languages written right to left (issue #1324): every sentence that takes a name gets it set apart in one place.
#[test]
fn the_names_of_a_collection_come_set_apart_in_arabic_but_not_in_english() {
    let articles = CollectionInfo {
        singular: "Article".into(),
        plural: "Articles".into(),
        ..CollectionInfo::default()
    };
    for (tag, set_apart) in [("en", false), ("ar", true)] {
        crate::i18n::set_language(tag);
        let mark = |s: &str| {
            if set_apart {
                format!("\u{2068}{s}\u{2069}")
            } else {
                s.to_string()
            }
        };
        assert_eq!(articles.one(), mark("article"), "{tag}");
        assert_eq!(articles.many(), mark("articles"), "{tag}");
        assert_eq!(articles.one_start(), mark("Article"), "{tag}");
        assert_eq!(
            articles.one_plain(),
            "article",
            "{tag}: a placeholder has no marks"
        );
        assert_eq!(articles.many_plain(), "articles", "{tag}: nor for several");
    }
    // The word for "item" is the language's own word: no marks around it.
    crate::i18n::set_language("ar");
    let plain = CollectionInfo::default();
    assert!(!plain.one().contains('\u{2068}'));
    crate::i18n::set_language("en");
}
