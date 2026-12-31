//! The sentences of the relation diagrams: what a person who cannot see the picture hears for each way to relate collections.

use super::*;

fn info(owner: &str, field: &str, target: &str, junction: &str) -> RelationInfo {
    RelationInfo {
        owner: owner.into(),
        field: field.into(),
        target: target.into(),
        junction: junction.into(),
        junction_default: String::new(),
        alias: String::new(),
        required: false,
        on_delete: String::new(),
    }
}

#[test]
fn many_to_one_names_the_field_and_the_key_it_points_at() {
    assert_eq!(
        many_to_one_sentence(&info("articles", "author", "authors", "")),
        "articles.author points to authors.id"
    );
    assert_eq!(
        many_to_one_sentence(&info("articles", "author", "", "")),
        "articles.author does not point at a collection yet"
    );
}

#[test]
fn one_to_many_says_which_side_holds_the_key() {
    assert_eq!(
        one_to_many_sentence(&info("authors", "author", "articles", "")),
        "articles.author points to authors.id, so one authors has many articles"
    );
    assert_eq!(
        one_to_many_sentence(&info("authors", "", "articles", "")),
        "articles will point back at authors.id: one authors has many articles"
    );
    assert_eq!(
        one_to_many_sentence(&info("authors", "", "", "")),
        "authors has many items of a collection that is not chosen yet"
    );
}

#[test]
fn many_to_many_names_the_junction_typed_or_the_default() {
    assert_eq!(
        default_junction(&info("posts", "", "tags", "")),
        "posts_tags"
    );
    assert_eq!(
        many_to_many_sentence(&info("posts", "", "tags", "")),
        "posts and tags are linked through posts_tags, which has posts_id and tags_id"
    );
    assert_eq!(
        many_to_many_sentence(&info("posts", "", "tags", "post_tag")),
        "posts and tags are linked through post_tag, which has posts_id and tags_id"
    );
    // The key the form was told of, when the usual one links two other collections (issue #1857).
    let taken = RelationInfo {
        junction_default: "posts_tags_1".into(),
        ..info("posts", "", "tags", "")
    };
    assert_eq!(default_junction(&taken), "posts_tags_1");
    // Keys that do not fit are cut as the server cuts them.
    let long = "k".repeat(63);
    let said = many_to_many_sentence(&info(&long, "", "tags", ""));
    let field = said.split(' ').rev().nth(2).unwrap_or_default();
    assert!(field.starts_with("kkk") && field.len() == 63, "{said}");
    assert!(said.ends_with(" and tags_id"), "{said}");
    assert_eq!(
        many_to_many_sentence(&info("posts", "", "", "")),
        "Choose the collection to link posts with"
    );
}

// The closest test is the one above; it cannot be extended because it is at the limit of lines and reads English (issue #1324).
#[test]
fn the_keys_in_the_sentences_are_set_apart_in_arabic() {
    crate::i18n::set_language("ar");
    let said = [
        many_to_one_sentence(&info("articles", "author", "authors", "")),
        one_to_many_sentence(&info("articles", "author", "authors", "")),
        one_to_one_sentence(&info("articles", "author", "authors", "")),
    ];
    let many = many_to_many_sentence(&info("posts", "", "tags", "post_tag"));
    crate::i18n::set_language("en");
    for words in said {
        for key in ["articles", "author", "authors"] {
            assert!(
                words.contains(&format!("\u{2068}{key}\u{2069}")),
                "{key}: {words}"
            );
        }
    }
    for key in ["posts", "tags", "post_tag", "posts_id", "tags_id"] {
        assert!(
            many.contains(&format!("\u{2068}{key}\u{2069}")),
            "{key}: {many}"
        );
    }
}
