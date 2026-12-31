//! Nested changes: what a value written to a relation field asks for. The value goes through the relation kind of
//! the field (`headla_core::model::relations`): a key links, null unlinks, and anything the kind does not read
//! as a nested change is left as it is for the ordinary value check, so a refusal says what it always said. The
//! targets of a kind that writes them (a one-to-many) are written through the ordinary item writer, in the
//! phase the kind names, in the same transaction; many-to-one writes none today.

use headla_core::model::relations;
use headla_core::{ApiError, ApiResult, Field};
use serde_json::Value;

/// The value to store for `f` after the relation kind has read what was written (a field that is not a
/// relation keeps its value).
pub(crate) fn resolve(f: &Field, raw: Value) -> ApiResult<Value> {
    let Some(kind) = relations::of(f) else {
        return Ok(raw);
    };
    let nested = kind
        .parse_nested(&raw)
        .map_err(|why| ApiError::field(f.field.as_str(), why))?;
    if let Some(key) = nested.link.into_iter().next() {
        return Ok(key);
    }
    Ok(if nested.unlink.is_empty() {
        raw
    } else {
        Value::Null
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::{Field, FieldType};
    use serde_json::json;

    fn author() -> Field {
        let kind = relations::kind("m2o");
        kind.map(|k| k.define("author", "authors"))
            .unwrap_or_else(|| Field::new("author", FieldType::M2o))
    }

    #[test]
    fn a_key_is_linked_a_null_is_unlinked_and_an_object_is_left_for_the_value_check() {
        let f = author();
        assert_eq!(resolve(&f, json!(7)).ok(), Some(json!(7)));
        assert_eq!(resolve(&f, json!("7")).ok(), Some(json!("7")));
        assert_eq!(resolve(&f, json!(null)).ok(), Some(json!(null)));
        let object = json!({"name": "x"});
        assert_eq!(resolve(&f, object.clone()).ok(), Some(object));
    }

    #[test]
    fn a_field_that_is_not_a_relation_keeps_its_value() {
        let title = Field::new("title", FieldType::String);
        assert_eq!(resolve(&title, json!("a")).ok(), Some(json!("a")));
    }
}
