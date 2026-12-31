//! The values of planned writes, held once (issue #1606): a request can give the same long value to thousands of items, so the writes of a
//! batch point at one copy of it.

use serde_json::{Map, Value};
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

/// The values the writes of one batch hold. An equal value is kept once.
#[derive(Default)]
pub struct ValuePool(HashSet<Arc<Value>>);

impl ValuePool {
    /// The one copy of `value`: that of an equal value seen before, or this one.
    pub fn share(&mut self, value: Arc<Value>) -> Arc<Value> {
        match self.0.get(&value) {
            Some(held) => held.clone(),
            None => {
                self.0.insert(value.clone());
                value
            }
        }
    }

    /// `values` by field, each of them the one copy of its value.
    pub fn share_all(&mut self, values: Map<String, Value>) -> SharedValues {
        let shared = values.into_iter().map(|(k, v)| (k, self.share(v.into())));
        SharedValues(shared.collect())
    }
}

/// Values by field, in the order they were sent. A clone points at the same values.
#[derive(Clone, Default)]
pub struct SharedValues(Vec<(String, Arc<Value>)>);

impl SharedValues {
    /// The value of `field`.
    pub fn get(&self, field: &str) -> Option<&Value> {
        let found = self.0.iter().find(|(name, _)| name == field);
        found.map(|(_, v)| v.as_ref())
    }

    /// A copy of the values, for the one write that is worked out now.
    pub fn to_map(&self) -> Map<String, Value> {
        let copies = self.0.iter().map(|(k, v)| (k.clone(), Value::clone(v)));
        copies.collect()
    }
}

/// Never the values: they are somebody's data.
impl fmt::Debug for ValuePool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ValuePool({} values)", self.0.len())
    }
}

/// Never the values: they are somebody's data.
impl fmt::Debug for SharedValues {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.0.iter().map(|(name, _)| name))
            .finish()
    }
}

// Closest test: `a_recalculation_keeps_what_the_caller_sent_and_logs_no_values` in `batch.rs`; it cannot be extended, because it knows no pool.
#[cfg(test)]
#[test]
fn an_equal_value_is_held_once_and_the_fields_keep_their_order() {
    use serde_json::json;
    let sent = json!({"title": "same", "body": "same", "a": [1, "x"]});
    let sent = sent.as_object().cloned().unwrap_or_default();
    let mut pool = ValuePool::default();
    let (one, two) = (pool.share_all(sent.clone()), pool.share_all(sent.clone()));
    let at = |s: &SharedValues, i: usize| s.0[i].1.clone();
    assert!(Arc::ptr_eq(&at(&one, 0), &at(&one, 1)));
    assert!(Arc::ptr_eq(&at(&one, 2), &at(&two, 2)));
    assert!(!Arc::ptr_eq(&at(&one, 0), &at(&one, 2)));
    assert_eq!(two.get("a"), Some(&json!([1, "x"])));
    assert_eq!(two.get("b"), None);
    let names: Vec<String> = two.to_map().keys().cloned().collect();
    assert_eq!(names, ["title", "body", "a"]);
    assert_eq!(two.to_map(), sent);
    assert_eq!(format!("{pool:?}"), "ValuePool(2 values)");
    assert_eq!(format!("{one:?}"), r#"["title", "body", "a"]"#);
}
