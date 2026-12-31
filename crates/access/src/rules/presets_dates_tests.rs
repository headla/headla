//! Tests of the presets of a date (issue #1411): a fixed one is read whole, and `now` has to pass the check of its field.
//!
//! The closest test is `a_preset_value_of_the_wrong_type_is_refused` in `presets_tests.rs`, which tries one value for each type on
//! fields without options and is near the length limit of that file.

use super::*;

#[test]
fn a_fixed_date_that_the_database_would_not_take_is_refused() {
    let want = "Value for field \"dateTime\" in collection \"articles\" must be a date like 2026-01-31 or 2026-01-31T09:30:00Z.";
    for wrong in ["2026-13-45", "2026-01-31 garbage", "2026-02-30"] {
        assert_eq!(refusal(asked(json!({ "dateTime": wrong }))), want);
    }
    assert!(saved(asked(json!({"dateTime": "2026-01-31T09:30:00Z"}))).is_ok());
}

#[test]
fn a_preset_of_now_has_to_lie_between_the_limits_of_the_field() {
    let check = |control: &str, options: Value| {
        let mut snap = project();
        let fields = snap.collections[0].fields.iter_mut();
        for f in fields.filter(|f| f.field == "dateTime") {
            f.control = Some(control.into());
            f.control_options = options.clone();
        }
        let change = GrantChange::check(&snap, asked(json!({"dateTime": now()})), NOW);
        change.map(|_| ()).map_err(|e| e.public_message())
    };
    let said = |what: &str| {
        Err(format!(
            "\"now\" can't be the preset of \"dateTime\": Value for field \"dateTime\" in collection \"articles\" {what}."
        ))
    };
    // The check is made on 1 January 2026, at midnight.
    for (control, options, want) in [
        (
            "date",
            json!({"max": "2025-12-31"}),
            said("must not be after 2025-12-31"),
        ),
        (
            "date",
            json!({"min": "2026-01-02"}),
            said("must not be before 2026-01-02"),
        ),
        (
            "datetime",
            json!({"min": "2026-01-01T00:01"}),
            said("must not be before 2026-01-01T00:01"),
        ),
        (
            "date",
            json!({"min": "2026-01-01", "max": "2026-01-01"}),
            Ok(()),
        ),
        ("datetime", json!({"max": "2026-12-31T00:00"}), Ok(())),
        // A time of day comes back every day, so the hour of the save (here midnight) says nothing about the later writes.
        ("time", json!({"min": "09:00", "max": "17:00"}), Ok(())),
    ] {
        assert_eq!(check(control, options.clone()), want, "{control} {options}");
    }
}
