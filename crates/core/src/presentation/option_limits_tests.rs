//! The longest texts and lists in the options of controls and formats: the most that `docs/limits.md` states passes, one more is refused
//! with that number (issue #1768).
//!
//! Closest existing test: `a_text_box_checks_its_placeholder_lines_and_longest_text` in `blocks.rs`, which checks one block; here one table
//! holds the limits of nine modules at their edge, and the module tests only have a value far from it, or none.

use super::*;
use crate::model::{Field, FieldType as T};
use serde_json::{json, Value};

/// What the check says about the options `options` of the control or format `name` of a field of type `t`.
fn refusal(t: T, (kind, name): (&str, &str), options: Value) -> Option<String> {
    let mut field = Field::new("x", t);
    let (id, given) = match kind {
        "control" => (&mut field.control, &mut field.control_options),
        _ => (&mut field.format, &mut field.format_options),
    };
    (*id, *given) = (Some(name.to_string()), options);
    match check_field(&field) {
        Ok(_) => None,
        Err(crate::ApiError::Invalid(e)) => Some(e[0].message.clone()),
        Err(other) => panic!("{other:?}"),
    }
}

/// `options` makes the options with that many characters or entries: `most` of them pass, one more is refused with the number.
fn holds(t: T, entry: (&str, &str), most: usize, options: &dyn Fn(usize) -> Value) {
    assert_eq!(refusal(t, entry, options(most)), None, "{entry:?} {most}");
    let said = refusal(t, entry, options(most + 1)).unwrap_or_default();
    assert!(
        said.contains(&format!("t most {most} ")),
        "{entry:?}: {said}"
    );
}

/// The options that hold one text: the type of the field, the control or format, the option and the most characters.
const TEXTS: [(T, (&str, &str), &str, usize); 10] = [
    (T::String, ("control", "text"), "placeholder", 200),
    (T::Float, ("control", "number"), "placeholder", 200),
    (T::String, ("control", "slug"), "placeholder", 200),
    (T::Text, ("control", "rich-text"), "placeholder", 200),
    (T::String, ("control", "slug"), "follows", 63),
    (T::Boolean, ("control", "toggle"), "label_on", 40),
    (T::Boolean, ("control", "toggle"), "label_off", 40),
    (T::Boolean, ("format", "yes-no"), "yes", 40),
    (T::Boolean, ("format", "yes-no"), "no", 40),
    (T::Float, ("format", "number-with-unit"), "unit", 16),
];

#[test]
fn the_most_characters_of_each_text_pass_and_one_more_is_refused_with_the_number() {
    for (t, entry, option, most) in TEXTS {
        holds(t, entry, most, &|n| json!({option: "a".repeat(n)}));
    }
    // The two options that fill in a date go together.
    for (long, other) in [
        ("set_when_field", "set_when_value"),
        ("set_when_value", "set_when_field"),
    ] {
        let date = ("control", "date");
        holds(
            T::DateTime,
            date,
            60,
            &|n| json!({long: "a".repeat(n), other: "a"}),
        );
    }
}

#[test]
fn the_most_entries_of_each_list_pass_and_one_more_is_refused_with_the_number() {
    let colors = |n: usize| -> Value { (0..n).map(|i| (i.to_string(), json!("red"))).collect() };
    let color = |n: usize| json!({"presets": vec!["#0e9f8e"; n]});
    holds(T::String, ("control", "color"), 24, &color);
    let tags = |n: usize| json!({"suggestions": vec!["a"; n]});
    holds(T::Json, ("control", "tags"), 200, &tags);
    let tag = |n: usize| json!({"suggestions": ["a".repeat(n)]});
    holds(T::Json, ("control", "tags"), 100, &tag);
    let badge = |n: usize| json!({"colors": colors(n)});
    holds(T::String, ("format", "badge"), 200, &badge);
}

#[test]
fn a_tag_has_at_most_100_characters() {
    let mut field = Field::new("x", T::Json);
    field.control = Some("tags".into());
    let tag = |n: usize| check_value(&field, json!(["a".repeat(n)]));
    assert_eq!(tag(100), Ok(json!(["a".repeat(100)])));
    assert!(format!("{:?}", tag(101)).contains("at most 100 characters"));
}
