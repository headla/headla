//! What the tests of the wire shapes share (issue #531): reading a recorded answer into a shape and writing it back.

use serde::{Deserialize, Serialize};

/// Read `recorded` as `T` and check that writing it back gives the same text.
pub(crate) fn round_trip<T: Serialize + for<'a> Deserialize<'a>>(recorded: &str) -> T {
    let shape: T = serde_json::from_str(recorded).unwrap();
    assert_eq!(
        serde_json::to_string(&shape).unwrap(),
        recorded,
        "the shape writes what the server wrote"
    );
    shape
}
