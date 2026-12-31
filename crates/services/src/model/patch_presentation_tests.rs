//! Tests of the control and format a field patch sets (moved out of patch_tests.rs to keep each file short).

use super::*;
use crate::testing::articles;
use serde_json::json;

fn patch(control: Value, options: Value) -> FieldPatch {
    FieldPatch {
        control: Some(control),
        control_options: Some(options),
        ..Default::default()
    }
}

#[test]
fn a_control_and_its_options_are_set_checked_and_reset_with_the_control() {
    let old = Field::new("body", FieldType::Text);
    let md = apply_field(
        &articles(),
        &old,
        &patch(json!("markdown"), json!({"rows": 12})),
    )
    .unwrap_or(old.clone());
    assert_eq!(md.control.as_deref(), Some("markdown"));
    assert_eq!(md.control_options["rows"], 12);
    // A new control starts with its own options, not the old control's.
    let long = FieldPatch {
        control: Some(json!("long-text")),
        ..Default::default()
    };
    let back = apply_field(&articles(), &md, &long).unwrap_or(md.clone());
    assert_eq!(back.control.as_deref(), Some("long-text"));
    assert_eq!(
        back.control_options["rows"], 6,
        "the defaults of long text, not the 12 of Markdown"
    );
    // The same control keeps what it has; null goes back to the control of the type.
    let same = FieldPatch {
        control: Some(json!("long-text")),
        ..Default::default()
    };
    assert_eq!(
        apply_field(&articles(), &back, &same).map(|f| f.control),
        Ok(Some("long-text".to_string()))
    );
    let reset =
        apply_field(&articles(), &back, &patch(Value::Null, Value::Null)).unwrap_or(back.clone());
    assert_eq!(reset.control, None);
    assert_eq!(reset.effective_control().id(), "long-text");
    // An empty name is no name: it goes back to the control of the type too.
    let empty = apply_field(&articles(), &md, &patch(json!(""), Value::Null));
    assert_eq!(empty.map(|f| f.control), Ok(None));
    for (control, options) in [
        (json!("image"), Value::Null),
        (json!(3), Value::Null),
        (json!("toggle"), Value::Null),
        (json!("markdown"), json!({"rows": 99})),
    ] {
        assert!(
            apply_field(&articles(), &old, &patch(control.clone(), options)).is_err(),
            "{control}"
        );
    }
}

#[test]
fn a_format_is_set_and_its_options_are_checked() {
    let old = Field::new("kg", FieldType::Float);
    let p = FieldPatch {
        format: Some(json!("number-with-unit")),
        format_options: Some(json!({"unit": "kg", "decimals": 1})),
        ..Default::default()
    };
    let f = apply_field(&articles(), &old, &p).unwrap_or(old.clone());
    assert_eq!(f.format.as_deref(), Some("number-with-unit"));
    assert_eq!(f.format_options["unit"], "kg");
    let bad = FieldPatch {
        format: Some(json!("badge")),
        ..Default::default()
    };
    assert!(
        apply_field(&articles(), &old, &bad).is_err(),
        "a float has no badge"
    );
    // A name that does not exist is repeated up to 64 characters (issue #1713).
    let long = Some(json!("k".repeat(1_000_000)));
    let told = "k".repeat(64);
    for (what, patch) in [
        (
            "control",
            FieldPatch {
                control: long.clone(),
                ..Default::default()
            },
        ),
        (
            "format",
            FieldPatch {
                format: long.clone(),
                ..Default::default()
            },
        ),
    ] {
        let said = format!("There is no {what} \"{told}…\".");
        let refused = apply_field(&articles(), &old, &patch).map(|f| f.field);
        assert_eq!(refused, Err(ApiError::field(what, said)));
    }
}

/// Choices give a text field another control and format when it names none, so the old options go with the old ones (issue #1540). The closest
/// test, the first one, names the control and is over 50 lines long already.
#[test]
fn choices_that_change_the_control_and_the_format_start_with_new_options() {
    let change = |f: &Field, p: FieldPatch| apply_field(&articles(), f, &p).expect("it is saved");
    let looks = |f: &Field| (f.effective_control().id(), f.effective_format().id());
    let choices = |list: Value| FieldPatch {
        choices: Some(list),
        ..Default::default()
    };
    let long = FieldPatch {
        control_options: Some(json!({"placeholder": "Mood", "max_length": 9})),
        format_options: Some(json!({"max_length": 7})),
        ..Default::default()
    };
    let text = change(&Field::new("mood", FieldType::String), long);
    let picked = change(&text, choices(json!(["a", "b"])));
    assert_eq!(looks(&picked), ("dropdown", "badge"));
    assert_eq!(picked.control_options, json!({"colors": {}}));
    assert_eq!(picked.format_options, json!({"colors": {}}));

    let back = change(&picked, choices(json!([])));
    assert_eq!(looks(&back), ("text", "plain"));
    let empty = json!({"placeholder": "", "max_length": null});
    assert_eq!(back.control_options, empty);
    assert_eq!(back.format_options, json!({"max_length": null}));

    // Options that come with the choices are taken, and are checked for the new control and format.
    let red = json!({"colors": {"a": "red"}});
    let colored = FieldPatch {
        control_options: Some(red.clone()),
        format_options: Some(red.clone()),
        ..choices(json!(["a"]))
    };
    let colored = change(&text, colored);
    assert_eq!(colored.control_options, red);
    assert_eq!(colored.format_options, red);
    let old_ones = FieldPatch {
        control_options: Some(json!({"max_length": 9})),
        ..choices(json!(["a"]))
    };
    assert!(apply_field(&articles(), &text, &old_ones).is_err());

    // Another choice changes neither the control nor the format: their options stay.
    let more = change(&colored, choices(json!(["a", "b"])));
    assert_eq!(more.control_options, red);
    assert_eq!(more.format_options, red);
}

/// A control and a format that are set stay when choices come, and so do their options; naming the ones the type gives starts them anew.
/// The closest test, the one above, has a field that names none.
#[test]
fn a_control_and_a_format_that_are_set_keep_their_options_when_choices_come() {
    let named = FieldPatch {
        control: Some(json!("text")),
        control_options: Some(json!({"placeholder": "Mood", "max_length": 9})),
        format: Some(json!("plain")),
        format_options: Some(json!({"max_length": 7})),
        ..Default::default()
    };
    let old = Field::new("mood", FieldType::String);
    let set = apply_field(&articles(), &old, &named).expect("it is saved");
    let choices = FieldPatch {
        choices: Some(json!(["a"])),
        ..Default::default()
    };
    let kept = apply_field(&articles(), &set, &choices).expect("it is saved");
    assert_eq!(kept.control_options, set.control_options);
    assert_eq!(kept.format_options, set.format_options);

    let unnamed = Field {
        control: None,
        format: None,
        ..set
    };
    let only_names = FieldPatch {
        control_options: None,
        format_options: None,
        ..named
    };
    let anew = apply_field(&articles(), &unnamed, &only_names).expect("it is saved");
    assert_eq!(anew.control_options["max_length"], Value::Null);
    assert_eq!(anew.format_options["max_length"], Value::Null);
}

/// The colours of choices that are gone go with them when the change brings no options (issue #1783). The closest test,
/// `choices_that_change_the_control_and_the_format_start_with_new_options`, is over 50 lines long already.
#[test]
fn choices_that_are_gone_take_their_colours_with_them() {
    let colors = json!({"colors": {"a": "red", "b": "green"}});
    let set = FieldPatch {
        choices: Some(json!(["a", "b"])),
        control: Some(json!("dropdown")),
        control_options: Some(colors.clone()),
        format: Some(json!("badge")),
        format_options: Some(colors.clone()),
        ..Default::default()
    };
    let old = apply_field(&articles(), &Field::new("mood", FieldType::String), &set);
    let old = old.expect("it is saved");
    let choices = |list: Value| FieldPatch {
        choices: Some(list),
        ..Default::default()
    };
    let green = json!({"colors": {"b": "green"}});
    let renamed = apply_field(&articles(), &old, &choices(json!(["c", "b"]))).expect("it is saved");
    assert_eq!(renamed.control_options, green);
    assert_eq!(renamed.format_options, green);

    // Options the change brings are checked as they are, and only the side it leaves out loses colours.
    let brought = |options: Value| FieldPatch {
        control_options: Some(options),
        ..choices(json!(["b"]))
    };
    let refused = apply_field(&articles(), &old, &brought(colors.clone())).map(|f| f.field);
    let said = "\"a\" is not one of the choices.";
    assert_eq!(refused, Err(ApiError::field("control_options", said)));
    let blue = json!({"colors": {"b": "blue"}});
    let one_side = apply_field(&articles(), &old, &brought(blue.clone())).expect("it is saved");
    assert_eq!(one_side.control_options, blue);
    assert_eq!(one_side.format_options, green);

    // A badge without choices may colour any value: a change that leaves it without choices keeps those colours.
    let free = Field {
        choices: vec![],
        control: None,
        control_options: Value::Null,
        ..old
    };
    let same = apply_field(&articles(), &free, &choices(json!([]))).expect("it is saved");
    assert_eq!(same.format_options, colors);
}
