//! The articles and their authors that the filter tests and the filter benchmark query (issue #531): one fixture, included
//! by `#[path]` from `src/query/query_tests.rs`, `tests/filter_props.rs` and `benches/filter_to_sql.rs`, so each names only
//! the fields of `articles` it needs.

use headla_core::{Collection, Field, FieldType, Snapshot};

/// `articles` with its primary key, `fields` and an `author` (many-to-one to `authors`), and `authors` with a `name`.
pub fn articles(fields: Vec<Field>) -> Snapshot {
    let mut author = Field::new("author", FieldType::M2o);
    author.related_collection = Some("authors".into());
    let mut own = vec![Field::primary_key()];
    own.extend(fields);
    own.push(author);
    let authors = vec![Field::primary_key(), Field::new("name", FieldType::String)];
    let collection = |name: &str, fields| Collection {
        collection: name.into(),
        fields,
        ..Default::default()
    };
    Snapshot {
        collections: vec![collection("articles", own), collection("authors", authors)],
        ..Default::default()
    }
}
