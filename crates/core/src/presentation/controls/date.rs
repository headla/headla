//! The `date` control: a day.

use crate::presentation::dates::{check_value, normalize, Shape, SET_WHEN_FIELD, SET_WHEN_VALUE};
use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed, BOX};

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    option("min", "Earliest day", OptionKind::Text).hint("2026-01-01"),
    SET_WHEN_FIELD,
    SET_WHEN_VALUE,
    option("max", "Latest day", OptionKind::Text).hint("2026-12-31"),
];

crate::presentation::entry::control_entry! {
    /// The `date` control.
    Date: "date", order 130,
    meta: ("Date", "A day, stored as midnight UTC of that day.", "calendar"),
    types: &[T::DateTime],
    rank: |_, _| None,
    normalize: |options, _| normalize(Shape::Day, options),
    check: |value, options, _, _| check_value(Shape::Day, &value, options).map(|()| value),
}

impl ControlScript for Date {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::DateTime),
            BOX,
            Typed(&[Type("2026-11-28")], "2026-11-28|11/28/2026", "\"2026-11-28*\""),
            Typed(&[Type("2026-12-01")], "2026-12-01|12/01/2026", "\"2026-12-01*\""),
        )
        .invalid(&["2026-13-45"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_are_days_and_a_value_stays_between_them() {
        let field = FieldCtx { field_type: T::DateTime, choices: &[] };
        assert!(ENTRY.normalize(&json!({"min": "2026-1-1"}), &field).unwrap_err().contains("YYYY-MM-DD"));
        let opts = json!({"min": "2026-01-01", "max": "2026-12-31"});
        let env = CleanEnv::default();
        assert!(ENTRY.check_value(json!("2026-06-01T00:00:00Z"), &opts, &field, &env).is_ok());
        assert!(ENTRY.check_value(json!("2025-12-31"), &opts, &field, &env).unwrap_err().contains("before"));
        assert!(ENTRY.check_value(json!("2027-01-01"), &opts, &field, &env).unwrap_err().contains("after"));
        // A day has no time, so no step of a time picker (issue #250).
        assert!(ENTRY.normalize(&json!({"step": 15}), &field).unwrap_err().contains("no step"));
        assert!(ENTRY.normalize(&Value::Null, &field).is_ok_and(|o| o.get("step").is_none()));
    }
}
