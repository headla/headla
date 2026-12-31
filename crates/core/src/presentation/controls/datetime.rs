//! The `datetime` control: a day and a time.

use crate::presentation::dates::{check_value, normalize, Shape, SET_WHEN_FIELD, SET_WHEN_VALUE, STEP};
use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, Typed, BOX};

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    option("min", "Earliest", OptionKind::Text).hint("2026-01-01T09:00"),
    SET_WHEN_FIELD,
    SET_WHEN_VALUE,
    option("max", "Latest", OptionKind::Text).hint("2026-12-31T17:30"),
    STEP,
];

crate::presentation::entry::control_entry! {
    /// The `datetime` control.
    DateTime: "datetime", order 150,
    meta: ("Date and time", "A day and a time, stored as an instant read as UTC.", "calendar-clock"),
    types: &[T::DateTime],
    rank: |field_type, _| (field_type == T::DateTime).then_some(1),
    normalize: |options, _| normalize(Shape::Stamp, options),
    check: |value, options, _, _| check_value(Shape::Stamp, &value, options).map(|()| value),
}

impl ControlScript for DateTime {
    /// The day is typed in the day box and the time in the time box beside it (with the keyboard: past the button of the calendar).
    fn script(&self) -> Script {
        const TIME: &str = "[data-testid={id}-time]";
        const SECOND: Sample = Sample {
            acts: &[Type("2026-12-01"), Click(TIME), Type("14:45")],
            shown: "2026-12-01 14:45|12/01/2026 14:45",
            stored: "\"2026-12-01T14:45:00*\"",
        };
        Script {
            shows: BOX,
            first: Sample {
                acts: &[Type("2026-11-28"), Click(TIME), Type("930")],
                shown: "2026-11-28 09:30|11/28/2026 09:30",
                stored: "\"2026-11-28T09:30:00*\"",
            },
            second: SECOND,
            keys: Sample { acts: &[Type("2026-12-01"), Key("Tab"), Key("Tab"), Type("14:45")], ..SECOND },
            clear: &[Click("[data-testid={id}-clear]")],
            invalid_in: &[(TIME, "25:00")],
            ..Script::typed(Setup::Field(T::DateTime), "[data-testid={id}-date]", Typed(&[], "", "null"), Typed(&[], "", "null"))
        }
        .invalid(&["2026-13-45"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_are_in_order() {
        let field = FieldCtx { field_type: T::DateTime, choices: &[] };
        let wrong = json!({"min": "2026-02-01T00:00", "max": "2026-01-01T00:00"});
        assert!(ENTRY.normalize(&wrong, &field).unwrap_err().contains("later"));
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"min": null, "max": null, "set_when_field": null, "set_when_value": null, "step": null}))
        );
        // "Fill in with the time when this field becomes …" (issue #317) needs both the field and the value.
        let half = json!({"set_when_field": "status"});
        assert!(ENTRY.normalize(&half, &field).unwrap_err().contains("go together"));
        let both = json!({"set_when_field": "status", "set_when_value": "published"});
        assert_eq!(ENTRY.normalize(&both, &field).map(|o| o["set_when_value"].clone()), Ok(json!("published")));
        // The picker's step (issue #250) divides an hour.
        assert_eq!(ENTRY.normalize(&json!({"step": 15}), &field).map(|o| o["step"].clone()), Ok(json!(15)));
        assert!(ENTRY.normalize(&json!({"step": 7}), &field).unwrap_err().contains("divides an hour"));
    }
}
