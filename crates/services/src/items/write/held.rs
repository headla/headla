//! What a planned write says of a key that an earlier write of the same batch may make (`KeyRef`): the payload of a nested item with the key
//! of its owner.

use headla_core::*;
use serde_json::{Map, Value};

/// The payload of a nested item with the key of its owner in the back-pointing field, so its value checks (a required field) pass and
/// its formulas and rules read that key.
pub(super) fn with_back(
    obj: &Map<String, Value>,
    back: Option<(&Field, KeyRef)>,
) -> Map<String, Value> {
    let mut obj = obj.clone();
    if let Some((f, key)) = back {
        obj.insert(f.field.clone(), key.value_in(f));
    }
    obj
}

/// What came of a write whose columns the caller did not name (Headla makes it for a relation field, or it was saved earlier, maybe by
/// somebody else): a refusal does not name a column that is hidden from the caller (issue #1377).
/// A value that is not valid (issue #1428) stays what it is: `only_known` has said it already.
pub(crate) fn unnamed<T>(written: ApiResult<T>) -> ApiResult<T> {
    match written {
        Err(ApiError::Unseen { shown, reason, .. })
            if matches!(*shown, ApiError::InvalidPayload(_)) =>
        {
            ApiError::unseen(ApiError::Forbidden, reason)
        }
        told => told,
    }
}

// Closest test: `a_link_value_a_stand_in_and_the_key_field_follow_the_kind` in `headla-core` (`model/key_kinds`). It cannot be
// extended: it reads the kinds alone, and this test reads the payload a nested item is checked with.
#[cfg(test)]
#[test]
fn a_nested_item_is_checked_with_a_stand_in_of_its_back_link_kind() {
    use headla_core::model::key_kinds::{text, uuid};
    let mut back = Field::new("post", FieldType::M2o);
    let obj = Map::from_iter([("title".to_string(), Value::from("x"))]);
    let post = |f: &Field| {
        with_back(&obj, Some((f, KeyRef::Made(0))))
            .get("post")
            .cloned()
    };
    assert_eq!(post(&back), Some(Value::from(0)));
    back.related_key = Some(uuid::kind());
    let nil = "00000000-0000-0000-0000-000000000000";
    assert_eq!(post(&back), Some(Value::from(nil)));
    // A back link to a collection of text keys (issue #509) stands in with a text key.
    back.related_key = Some(text::kind());
    assert_eq!(post(&back), Some(Value::from("stand-in")));
    assert_eq!(with_back(&obj, None), obj);
    // A key that is there is no stand-in: formulas and rules read it (issue #1038).
    let known = with_back(&obj, Some((&back, KeyRef::Known(Key::Number(7)))));
    assert_eq!(known.get("post"), Some(&Value::from(7)));
}
