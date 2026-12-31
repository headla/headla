//! Tests of controls and formats: defaults, which fit which type, typed options and values.

use super::support::{choices, long_and_told, with};
use super::*;
use crate::model::{Field, FieldType};
use serde_json::{json, Value};

/// What the checks make of a field of type `t` shown with the format `f` and its options `o`.
fn fmt(t: FieldType, f: &str, o: Value) -> crate::ApiResult<Field> {
    let mut x = Field::new("x", t);
    x.format = Some(f.to_string());
    x.format_options = o;
    check_field(&x)
}

fn why(f: &Field) -> String {
    match check_field(f) {
        Err(crate::ApiError::Invalid(e)) => format!("{}: {}", e[0].field, e[0].message),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_field_without_settings_gets_a_control_and_a_format_from_its_type() {
    use FieldType as T;
    let expect = [
        (T::String, "text", "plain"),
        (T::Text, "long-text", "plain"),
        (T::Integer, "number", "plain"),
        (T::Float, "number", "plain"),
        (T::Boolean, "toggle", "yes-no"),
        (T::DateTime, "datetime", "formatted-date"),
        (T::Json, "code", "plain"),
        (T::Uuid, "text", "plain"),
        (T::M2o, "relation", "related-item-title"),
        (T::O2m, "list-picker", "related-items"),
        (T::M2m, "tag-picker", "related-items"),
        (T::O2o, "linked-item", "related-item-title"),
        (T::O2oInverse, "linked-item", "related-item-title"),
    ];
    for (t, control, format) in expect {
        let f = Field::new("x", t);
        assert_eq!(
            (f.effective_control().id(), f.effective_format().id()),
            (control, format),
            "{t:?}"
        );
        assert!(check_field(&f).is_ok(), "{t:?} works without any setup");
    }
    let list = choices(Field::new("x", T::String), &["a", "b"]);
    assert_eq!(
        (list.effective_control().id(), list.effective_format().id()),
        ("dropdown", "badge")
    );
}

#[test]
fn every_control_and_every_format_has_a_name_a_label_and_a_type_that_fits() {
    for c in controls::shared().all() {
        assert_eq!(controls::shared().get(c.id()).map(|x| x.id()), Some(c.id()));
        assert!(!c.meta().label.is_empty() && !c.types().is_empty());
    }
    for f in formats::shared().all() {
        assert_eq!(formats::shared().get(f.id()).map(|x| x.id()), Some(f.id()));
        assert!(!f.meta().label.is_empty() && !f.types().is_empty());
    }
    // The user control came with issue #393.
    assert_eq!(controls::shared().all().len(), 25);
    // Issue #249 added the colour swatch and currency formats (their ids are held in `registry_tests`); #393 the user-name format.
    assert_eq!(formats::shared().all().len(), 13);
    assert!(formats::shared().get("user-name").is_some());
    // The slug control came with issue #278.
    assert!(controls::shared().get("slug").is_some());
    // The file and image controls and the thumbnail format came with issue #3.
    assert!(controls::shared().get("image").is_some() && controls::shared().get("file").is_some());
    assert!(formats::shared().get("thumbnail").is_some());
    // Every type has at least one control and one format, and its default is among them.
    for t in crate::model::types::fixture_tests::ALL {
        assert!(
            controls::for_type(t)
                .iter()
                .any(|c| c.id() == controls::default_for(t, false).id()),
            "{t:?}"
        );
        assert!(
            formats::for_type(t)
                .iter()
                .any(|f| f.id() == formats::default_for(t, false).id()),
            "{t:?}"
        );
    }
}

#[test]
fn a_control_or_format_that_does_not_fit_the_type_is_refused_and_says_what_fits() {
    let f = with(FieldType::Boolean, Some("markdown"), Value::Null);
    let e = why(&f);
    assert!(e.starts_with("control:") && e.contains("toggle"), "{e}");
    let mut g = Field::new("x", FieldType::String);
    g.format = Some("yes-no".to_string());
    let e = why(&g);
    assert!(e.starts_with("format:") && e.contains("plain"), "{e}");
    let e = why(&with(FieldType::String, Some("dropdown"), Value::Null));
    assert!(e.contains("choices"), "a dropdown needs choices: {e}");
    assert!(check_field(&choices(
        with(FieldType::String, Some("radio"), Value::Null),
        &["a"]
    ))
    .is_ok());
}

#[test]
fn options_are_typed_checked_and_stored_complete() {
    let saved = check_field(&with(
        FieldType::Text,
        Some("markdown"),
        json!({"rows": 12}),
    ))
    .unwrap();
    assert_eq!(
        saved.control_options,
        json!({"placeholder": "", "rows": 12, "max_length": null, "preview": true})
    );
    let slider = check_field(&with(FieldType::Integer, Some("slider"), Value::Null)).unwrap();
    assert_eq!(
        slider.control_options,
        json!({"min": 0.0, "max": 100.0, "step": 1.0})
    );
}

#[test]
fn bad_options_are_refused_and_name_what_is_wrong() {
    let bad = |t, c, o: Value| why(&with(t, Some(c), o));
    assert!(
        bad(FieldType::Text, "long-text", json!({"rows": 1})).contains("rows is between 2 and 40")
    );
    assert!(
        bad(FieldType::Text, "long-text", json!({"colour": "red"})).starts_with("control_options:")
    );
    assert!(
        bad(FieldType::Text, "long-text", json!({"rows": "many"})).starts_with("control_options:")
    );
    // An option nobody knows is repeated up to 64 characters (issue #1705).
    let long = json!({"k".repeat(1_000_000): 1});
    let told = format!("unknown field `{}…`", "k".repeat(64));
    let said = bad(FieldType::Text, "long-text", long);
    assert!(said.contains(&told) && said.len() < 300);
    assert!(bad(FieldType::Text, "long-text", json!([1])).contains("object"));
    assert!(
        bad(FieldType::Integer, "slider", json!({"min": 5, "max": 5}))
            .contains("min is less than max")
    );
    assert!(bad(FieldType::Integer, "slider", json!({"step": 0})).contains("step"));
    assert!(bad(FieldType::Integer, "slider", json!({"step": 0.5})).contains("whole"));
    assert!(bad(FieldType::String, "color", json!({"presets": ["red"]})).contains("#rrggbb"));
    assert!(bad(FieldType::DateTime, "date", json!({"min": "2026-1-1"})).contains("YYYY-MM-DD"));
    assert!(bad(FieldType::DateTime, "time", json!({"min": "25:00"})).contains("HH:MM"));
    assert!(bad(
        FieldType::DateTime,
        "datetime",
        json!({"min": "2026-02-01T00:00", "max": "2026-01-01T00:00"})
    )
    .contains("later"));
    assert!(bad(FieldType::M2o, "relation", json!({"limit": 0})).contains("limit"));
    assert!(bad(FieldType::Json, "code", json!({"language": "cobol"})).contains("language"));
    assert!(bad(FieldType::Json, "tags", json!({"max_tags": 0})).contains("max_tags"));
    // A refusal repeats at most 64 characters of a text that was sent (issue #1713).
    let (long, told) = long_and_told();
    let rows = bad(FieldType::Text, "long-text", json!({"rows": long}));
    assert!(rows.contains(&format!("string \"{told}\", expected u32")));
    let unknown = bad(FieldType::Text, "long-text", json!({(long.as_str()): 1}));
    assert!(unknown.contains(&format!("field `{told}`, expected")));
    let presets = bad(FieldType::String, "color", json!({"presets": [long]}));
    assert!(presets.contains(&format!("\"{told}\" is not a colour")));
    assert!([rows, unknown, presets].iter().all(|m| m.len() < 300));
}

#[test]
fn colours_are_names_of_the_palette_and_for_choices_that_exist() {
    let drop = |colors: Value| {
        choices(
            with(
                FieldType::String,
                Some("dropdown"),
                json!({"colors": colors}),
            ),
            &["draft", "live"],
        )
    };
    assert!(check_field(&drop(json!({"draft": "grey", "live": "green"}))).is_ok());
    assert!(why(&drop(json!({"live": "pink"}))).contains("not a colour"));
    assert!(why(&drop(json!({"gone": "red"}))).contains("not one of the choices"));
    let (long, told) = long_and_told();
    for colors in [json!({"live": long}), json!({(long.as_str()): "red"})] {
        let said = why(&drop(colors));
        assert!(said.contains(&format!("\"{told}\" is not")) && said.len() < 300);
    }
    let mut badge = choices(Field::new("x", FieldType::String), &["a"]);
    badge.format = Some("badge".to_string());
    badge.format_options = json!({"colors": {"a": "violet"}});
    assert_eq!(
        check_field(&badge).unwrap().format_options,
        json!({"colors": {"a": "violet"}})
    );
    badge.format_options = json!({"colors": {"a": "#ff0000"}});
    assert!(
        why(&badge).starts_with("format_options:"),
        "a hex code is not a palette colour"
    );
}

#[test]
fn format_options_are_checked_and_a_link_cannot_run_script() {
    let unit = fmt(FieldType::Float, "number-with-unit", json!({"unit": "kg"})).unwrap();
    assert_eq!(
        unit.format_options,
        json!({"unit": "kg", "position": "after", "decimals": null})
    );
    assert!(fmt(
        FieldType::Float,
        "number-with-unit",
        json!({"decimals": 11})
    )
    .is_err());
    assert!(fmt(
        FieldType::Float,
        "number-with-unit",
        json!({"unit": "x".repeat(17)})
    )
    .is_err());
}

#[test]
fn a_link_has_no_prefix_that_can_run_script_and_the_words_of_yes_no_are_checked() {
    for prefix in ["", "https://", "mailto:", "tel:", "http://"] {
        assert!(
            fmt(FieldType::String, "link", json!({"prefix": prefix})).is_ok(),
            "{prefix}"
        );
    }
    for prefix in ["javascript:", "data:", "file://", "HTTPS://"] {
        assert!(
            fmt(FieldType::String, "link", json!({"prefix": prefix})).is_err(),
            "{prefix}"
        );
    }
    assert!(fmt(
        FieldType::Boolean,
        "yes-no",
        json!({"yes": "Ja", "no": "Nein"})
    )
    .is_ok());
    assert!(fmt(FieldType::Boolean, "yes-no", json!({"yes": " "})).is_err());
    assert_eq!(
        fmt(FieldType::DateTime, "formatted-date", Value::Null)
            .unwrap()
            .format_options,
        json!({"style": "datetime"})
    );
    assert!(fmt(
        FieldType::DateTime,
        "formatted-date",
        json!({"style": "week"})
    )
    .is_err());
}

#[test]
fn a_field_stored_before_the_registries_reads_back_the_same() {
    // The JSON of a field as it was stored when the control and the format were enums: the same
    // strings, so nothing is migrated.
    let stored = json!({
        "field": "status", "type": "string", "choices": ["draft", "live"],
        "control": "dropdown", "control_options": {"colors": {"live": "green"}},
        "format": "badge", "format_options": {"colors": {"live": "green"}}
    });
    let field: Field = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(field.control.as_deref(), Some("dropdown"));
    assert_eq!(field.format.as_deref(), Some("badge"));
    assert_eq!(field.effective_control().id(), "dropdown");
    let saved = check_field(&field).unwrap();
    assert_eq!(saved.control_options, stored["control_options"]);
    assert_eq!(saved.format_options, stored["format_options"]);
    let again = serde_json::to_value(&field).unwrap();
    assert_eq!(again["control"], stored["control"]);
    assert_eq!(again["format"], stored["format"]);
    let none: Field = serde_json::from_value(json!({"field": "x", "type": "text"})).unwrap();
    assert!(none.control.is_none() && none.format.is_none());
    assert_eq!(serde_json::to_value(&none).unwrap()["control"], Value::Null);
}
