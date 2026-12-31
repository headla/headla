//! What a write of a collection with formulas or rules sends, as its refusal reads it: its row is only worked out when the write runs.
//!
//! New file: the closest is `refusal_tests.rs`, which would be over 300 lines with these cases.

use super::sent;
use headla_core::*;
use serde_json::{json, Value};

// The closest test is `a_write_of_a_batch_sends_its_values_and_a_column_filled_for_it_is_not_empty` in `refusal_tests.rs`;
// a ruled update keeps its row empty until the lock, so the sent values come from its `Recalc`.
#[test]
fn a_ruled_update_of_a_batch_still_sends_its_values_for_the_refusal() {
    let said = json!({"author": null})
        .as_object()
        .cloned()
        .unwrap_or_default();
    let w = Write {
        collection: "articles".into(),
        change: Change::Update(KeyRef::Known(Key::Number(1))),
        row: vec![],
        refs: vec![],
        audit: Audit::new_item(&Caller::anon(), "update", "articles"),
        recalc: Some(Recalc::new(ValuePool::default().share_all(said), |_, _| {
            Ok(vec![])
        })),
    };
    assert_eq!(Value::Object(sent(&w)), json!({"author": null}));
    // Issue #1038: a new item sends what its rules made of the values, and a key that the batch makes is not empty.
    let ruled = |_: Option<&Item>, _: &Row| {
        let value = ColumnValue::Value(json!("set").into());
        Ok(vec![(Field::new("author", FieldType::String), value)])
    };
    let new = Write {
        change: Change::Insert(None),
        refs: vec![(Field::new("owner", FieldType::Integer), 0)],
        recalc: w
            .recalc
            .as_ref()
            .map(|r| Recalc::new(r.sent().clone(), ruled)),
        ..w
    };
    let said = Value::Object(sent(&new));
    assert_eq!(said, json!({"author": "set", "owner": true}));
}
