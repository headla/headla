//! The memory a value of an answer takes (issue #1632). An answer is built whole, so what counts is the values in memory and not their
//! text: a list of small numbers is two characters for each number and many times that in memory.

use super::Item;
use serde_json::Value;

/// What a value takes itself: a number or null is all of it, a text, a list or an object has the rest elsewhere.
const VALUE: usize = size_of::<Value>();

/// What a field of an object takes: the hash of its name, the name and the value, without the text of either.
const FIELD: usize = size_of::<(usize, String, Value)>();

/// What finding a field by its name takes: the number of the field, and one byte that says whether the place is taken.
const PLACE: usize = size_of::<usize>() + 1;

/// The bytes `value` takes, everything in it included.
pub fn held(value: &Value) -> usize {
    VALUE + elsewhere(value)
}

/// The bytes `value` takes beside the [`VALUE`] of its own.
fn elsewhere(value: &Value) -> usize {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => 0,
        Value::String(text) => text.len(),
        Value::Array(items) => items.iter().map(held).sum(),
        Value::Object(fields) => in_fields(fields),
    }
}

/// The bytes the item `row` takes, everything in it included.
pub(super) fn held_by(row: &Item) -> usize {
    VALUE + in_fields(row)
}

/// The bytes the fields of an object take.
fn in_fields(fields: &Item) -> usize {
    let texts = fields.iter().map(|(name, v)| name.len() + elsewhere(v));
    room(fields.len()) + texts.sum::<usize>()
}

/// The bytes an object of so many fields takes for them. A copy keeps as much room for more fields as its table has: the places are a
/// power of two, at least 4, of which one in eight (at least one) stays free, and there is room for a field for each of the others.
fn room(fields: usize) -> usize {
    if fields == 0 {
        return 0;
    }
    let places = (fields + fields.div_ceil(7)).next_power_of_two().max(4);
    places * PLACE + (places - places.div_ceil(8)) * FIELD
}

#[cfg(test)]
mod tests {
    use super::held;
    use serde_json::{json, Map, Value};

    // The closest test is `the_items_shown_in_others_take_at_most_64_mb_together` in `services/src/items/read/written_tests.rs`: its long texts are so large that
    // the size of a number, a list or a name does not show in it. The numbers are those of a 64-bit server.
    #[test]
    fn a_value_takes_72_bytes_and_its_text_and_what_is_in_it() {
        for plain in [json!(null), json!(true), json!(12_345), json!("")] {
            assert_eq!(held(&plain), 72, "{plain}");
        }
        assert_eq!(held(&json!("caf\u{e9}")), 77, "bytes, not characters");
        assert_eq!(held(&json!([1, "ab"])), 218, "72 for the list, 72 and 74");
        assert_eq!(
            held(&json!({"id": 1})),
            422,
            "72, a name of 2 and room for 3 fields"
        );
        assert_eq!(held(&json!({"a": [1], "b": {}})), 494);
    }

    /// An object has room for 3, 7, 14, 28 … fields of 104 bytes, and for 4, 8, 16, 32 … numbers that find them, of 9 bytes.
    #[test]
    fn an_object_takes_the_room_it_keeps_for_more_fields() {
        for (fields, room) in [
            (0, 0),
            (1, 348),
            (3, 348),
            (4, 800),
            (7, 800),
            (8, 1_600),
            (14, 1_600),
            (15, 3_200),
            (28, 3_200),
            (29, 6_400),
        ] {
            let names = (0..fields).map(|n| (format!("f{n:02}"), Value::Null));
            let object = Value::Object(names.collect::<Map<_, _>>());
            assert_eq!(held(&object), 72 + room + 3 * fields, "{fields} fields");
        }
    }
}
