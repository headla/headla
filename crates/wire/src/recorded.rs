//! A test helper of the wire shapes: a recorded body is read into its shape and written back to the same JSON, so a shape can
//! neither drop nor add a member. One copy for every module that holds a shape to a recorded body (issue #820).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `recorded` read as `T`, after checking that `T` writes it back unchanged.
pub(crate) fn round_trip<T: Serialize + for<'a> Deserialize<'a>>(recorded: &str) -> T {
    let shape: T = serde_json::from_str(recorded).unwrap();
    let again = serde_json::to_value(&shape).unwrap();
    assert_eq!(again, serde_json::from_str::<Value>(recorded).unwrap());
    shape
}
