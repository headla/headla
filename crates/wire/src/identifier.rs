//! The key of a collection or a field as the API document describes it (issue #1242): one pattern for every body that names a new key.
//! The rule the server checks is `valid_identifier` of `headla-core`; `crates/server/tests/rename.rs` holds the two together.

/// A small letter first, then small letters, digits or `_`; at most 63 characters.
pub const PATTERN: &str = "^[a-z][a-z0-9_]{0,62}$";

/// The schema of a new key: `schema(schema_with = crate::identifier::new_key)` on the member that holds it.
#[cfg(feature = "openapi")]
pub(crate) fn new_key() -> utoipa::openapi::schema::Object {
    use utoipa::openapi::schema::{ObjectBuilder, Type};
    ObjectBuilder::new()
        .schema_type(Type::String)
        .pattern(Some(PATTERN))
        .description(Some("The new key: a small letter first, then small letters, digits or `_`; at most 63 characters"))
        .build()
}

/// Closest test: `crates/server/tests/rename.rs` checks the pattern in the published document, but mutation testing runs only this
/// crate's tests, so the schema is pinned here as well.
#[cfg(all(test, feature = "openapi"))]
mod tests {
    #[test]
    fn a_new_key_is_a_text_of_the_pattern() {
        let key = serde_json::to_value(super::new_key()).unwrap_or_default();
        assert_eq!(key["type"], "string");
        assert_eq!(key["pattern"], "^[a-z][a-z0-9_]{0,62}$");
        assert!(key["description"].is_string(), "{key}");
    }
}
