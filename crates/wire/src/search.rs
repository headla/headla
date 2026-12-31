//! The shapes of `/search` (issue #29): the hits of the project-wide search, grouped by collection.

use serde::Serialize;
use serde_json::Value;

/// One item found.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Hit {
    /// The key of the item (a number or a UUID, as the collection makes them).
    #[cfg_attr(feature = "openapi", schema(schema_with = key))]
    pub key: Value,
    /// The text that names the item: its title field, or its key when it has no title the caller may read; at most 200 characters, `…` included.
    pub title: String,
    /// The line around a match the title does not show (in another field, or behind the cut of a long title); null when the title shows the match.
    pub snippet: Option<String>,
}

/// The schema of a key: a whole number or a UUID, so the document names the shape of a hit (issue #829).
#[cfg(feature = "openapi")]
fn key() -> utoipa::openapi::schema::Schema {
    use utoipa::openapi::schema::{ObjectBuilder, OneOfBuilder, Type};
    OneOfBuilder::new()
        .item(ObjectBuilder::new().schema_type(Type::Integer))
        .item(ObjectBuilder::new().schema_type(Type::String))
        .description(Some("The key of the item: a whole number or a UUID"))
        .into()
}

/// The hits of one collection, best first.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Group {
    /// The collection, by its key.
    pub collection: String,
    /// How many of its items match in all (more than the hits when there are more than the limit).
    pub matching: i64,
    pub hits: Vec<Hit>,
}

crate::json_read!(Hit {
    key: default,
    title,
    snippet
});

crate::json_read!(Group {
    collection,
    matching,
    hits: default
});

/// Closest test: `crates/api/tests/openapi_answers.rs` checks the published document, but mutation testing runs only
/// this crate's tests, so the shape of the key schema is pinned here as well.
#[cfg(all(test, feature = "openapi"))]
mod tests {
    use serde_json::{json, Value};
    use utoipa::openapi::schema::Schema;

    #[test]
    fn key_is_one_of_a_whole_number_or_a_string() {
        let Schema::OneOf(one_of) = super::key() else {
            panic!("the key schema is not a oneOf");
        };
        let kinds: Vec<Value> = one_of
            .items
            .iter()
            .map(|item| serde_json::to_value(item).unwrap_or_default())
            .collect();
        assert_eq!(
            kinds,
            vec![json!({"type": "integer"}), json!({"type": "string"})]
        );
        assert_eq!(
            one_of.description.as_deref(),
            Some("The key of the item: a whole number or a UUID")
        );
    }
}
