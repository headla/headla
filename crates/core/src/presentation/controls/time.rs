//! The `time` control: a time of day.

use crate::presentation::dates::{check_value, normalize, Shape, STEP};
use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed, BOX};

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    option("min", "Earliest time", OptionKind::Text).hint("09:00"),
    option("max", "Latest time", OptionKind::Text).hint("17:30"),
    STEP,
];

crate::presentation::entry::control_entry! {
    /// The `time` control.
    Time: "time", order 140,
    meta: ("Time", "A time of day, stored on 1970-01-01 UTC.", "clock"),
    types: &[T::DateTime],
    rank: |_, _| None,
    time_of_day: true,
    normalize: |options, _| normalize(Shape::Clock, options),
    check: |value, options, _, _| check_value(Shape::Clock, &value, options).map(|()| value),
}

impl ControlScript for Time {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::DateTime),
            BOX,
            Typed(&[Type("930")], "09:30", "\"*09:30*\""),
            Typed(&[Type("14:45")], "14:45", "\"*14:45*\""),
        )
        .invalid(&["25:00"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_are_times_and_a_value_stays_between_them() {
        let field = FieldCtx { field_type: T::DateTime, choices: &[] };
        assert!(ENTRY.normalize(&json!({"min": "25:00"}), &field).unwrap_err().contains("HH:MM"));
        let opts = json!({"min": "08:00", "max": "18:00"});
        let env = CleanEnv::default();
        assert!(ENTRY.check_value(json!("1970-01-01T09:30:00Z"), &opts, &field, &env).is_ok());
        assert!(ENTRY.check_value(json!("1970-01-01T19:00:00Z"), &opts, &field, &env).is_err());
        // The picker offers a time every `step` minutes (issue #250): a number that divides an hour.
        for good in [1, 5, 15, 30, 60] {
            assert_eq!(ENTRY.normalize(&json!({"step": good}), &field).map(|o| o["step"].clone()), Ok(json!(good)));
        }
        for bad in [0, 7, 45, 90] {
            assert!(ENTRY.normalize(&json!({"step": bad}), &field).unwrap_err().contains("divides an hour"), "{bad}");
        }
    }
}
