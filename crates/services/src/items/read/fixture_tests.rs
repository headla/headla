//! A helper of the tests of the item read (issue #533): the articles and authors that the deep read and the related-column
//! checks run over, so each test file keeps only its own cases.

pub(super) use crate::testing::collection;
use headla_core::model::relations;
use headla_core::*;

/// A many-to-one field `name` that points at `to`.
pub(super) fn relation(name: &str, to: &str) -> Field {
    relations::kind("m2o")
        .map(|k| k.define(name, to))
        .unwrap_or_else(|| Field::new(name, FieldType::String))
}

/// Articles (a title and an author) and authors (a name, the text field `private` and a boss who is an author): two
/// levels of relation.
pub(super) fn articles_and_authors(private: &str) -> Vec<Collection> {
    let text = |name: &str| Field::new(name, FieldType::String);
    vec![
        collection(
            "articles",
            vec![text("title"), relation("author", "authors")],
        ),
        collection(
            "authors",
            vec![text("name"), text(private), relation("boss", "authors")],
        ),
    ]
}
