//! Helpers of the tests of the controls and formats (issue #533): a field with a control and its options, and its choices,
//! shared by the tests of the checks and of the values.

use crate::model::{Field, FieldType};
use serde_json::Value;

/// A field `x` of type `t` with the control `control` (none: the default of its type) and its options.
pub(super) fn with(t: FieldType, control: Option<&str>, options: Value) -> Field {
    let mut f = Field::new("x", t);
    f.control = control.map(String::from);
    f.control_options = options;
    f
}

/// The field `f` with the choices `list`.
pub(super) fn choices(mut f: Field, list: &[&str]) -> Field {
    f.choices = list.iter().map(|s| s.to_string()).collect();
    f
}

/// A text of a million characters that a client sent, and how a refusal repeats it.
pub(super) fn long_and_told() -> (String, String) {
    ("k".repeat(1_000_000), format!("{}…", "k".repeat(64)))
}
