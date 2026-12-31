//! What changes of a field every file has. The closest test, `the_fields_every_file_has_keep_their_names_and_a_project_renames_its_own` in
//! `system_tests.rs`, holds the names; it has no change of an option.

use super::*;
use crate::items::rules::Rule;
use crate::model::FieldType;

/// A change of one option.
type Change = fn(&mut Field);

fn field(name: &str, kind: FieldType) -> Field {
    Field::new(name, kind)
}

/// The option that is refused when `change` is made to `old`, a field of `files` that Headla makes as `made`.
fn refused_from(old: &Field, made: &Field, change: impl Fn(&mut Field)) -> Option<String> {
    let mut new = old.clone();
    change(&mut new);
    let refused = check("files", old, &new, Some(made)).err()?;
    let first = refused.field_errors().into_iter().next()?;
    assert!(first.message.contains(&format!("\"{}\"", old.field)));
    Some(first.field)
}

fn refused(old: &Field, change: impl Fn(&mut Field)) -> Option<String> {
    refused_from(old, old, change)
}

#[test]
fn only_the_words_and_the_look_of_a_field_every_file_has_change() {
    let title = field("title", FieldType::String);
    let open = refused(&title, |f| {
        f.label = Some("Name".into());
        f.help_text = "What people read".into();
        f.control = Some("long-text".into());
        f.place = Some(crate::Place::Details);
        f.width = Some(crate::Width::Half);
    });
    assert_eq!(open, None);
    let changes: [(&str, Change); 14] = [
        ("required", |f| f.required = true),
        ("readonly", |f| f.readonly = true),
        ("hidden", |f| f.hidden = true),
        ("searchable", |f| f.searchable = false),
        ("full_text", |f| f.full_text = true),
        ("unique", |f| f.unique = true),
        ("index", |f| f.index = true),
        ("default_value", |f| f.default_value = json!("x")),
        ("choices", |f| f.choices = vec!["a".into()]),
        ("formula", |f| f.formula = Some("'x'".into())),
        ("rules", |f| f.rules = vec![Rule::default()]),
        ("section", |f| f.section = Some("Facts".into())),
        ("collapsible", |f| f.collapsible = true),
        ("format", |f| f.format = Some("badge".into())),
    ];
    for (option, change) in changes {
        assert_eq!(refused(&title, change).as_deref(), Some(option));
        // A field the project added, and a field with the same name in another collection, are its own.
        for (collection, name) in [("files", "alt_text"), ("articles", "title")] {
            let old = field(name, FieldType::String);
            let mut new = old.clone();
            change(&mut new);
            let own = check(collection, &old, &new, None);
            assert!(own.is_ok(), "{collection}.{name}: {own:?}");
        }
    }
    // Naming the format the type gives is no change.
    let named = title.effective_format().id();
    assert_eq!(refused(&title, |f| f.format = Some(named.into())), None);
    // Nor are the options that format has when none are set, as the API shows them.
    let full = title.format_options_full();
    assert_ne!(full, title.format_options);
    let shown = |f: &mut Field| f.format_options = full.clone();
    assert_eq!(refused(&title, shown), None);
}

/// The settings the dialog of the admin shows. The closest test, the one above, asks for changes and cannot see what a dialog offers.
#[test]
fn the_settings_a_project_may_change_are_the_words_and_the_look() {
    let written: Vec<&[&str]> = OwnSetting::ALL.iter().map(|s| s.options()).collect();
    let wanted: [&[&str]; 5] = [
        &["label"],
        &["control", "control_options"],
        &["place"],
        &["width"],
        &["help_text"],
    ];
    assert_eq!(written, wanted);
}

#[test]
fn an_option_changed_before_it_was_refused_goes_back_to_what_headla_made() {
    let made = field("filename", FieldType::String);
    let mut old = made.clone();
    old.unique = true;
    old.formula = Some("'x'".into());
    let look = |f: &mut Field| f.label = Some("Name".into());
    assert_eq!(refused_from(&old, &made, look), None, "the rest is kept");
    let back = |f: &mut Field| {
        f.unique = false;
        f.formula = None;
    };
    assert_eq!(refused_from(&old, &made, back), None);
    let other = |f: &mut Field| f.formula = Some("'y'".into());
    assert_eq!(refused_from(&old, &made, other).as_deref(), Some("formula"));
}

#[test]
fn a_control_that_does_not_take_what_an_upload_writes_is_refused() {
    let set = |id: &'static str, options: Value| {
        move |f: &mut Field| {
            f.control = Some(id.into());
            f.control_options = options.clone();
        }
    };
    let short = |most: u32| set("text", json!({ "max_length": most }));
    let string = |name| field(name, FieldType::String);
    for name in ["title", "filename", "type", "checksum"] {
        let color = refused(&string(name), set("color", json!({})));
        assert_eq!(color.as_deref(), Some("control"), "{name}");
        let few = refused(&string(name), short(10));
        assert_eq!(few.as_deref(), Some("control"), "{name}");
        assert_eq!(refused(&string(name), short(120)), None, "{name}");
    }
    assert_eq!(
        refused(&string("filename"), short(119)).as_deref(),
        Some("control")
    );
    let rich = refused(&string("filename"), set("rich-text", json!({})));
    assert_eq!(rich.as_deref(), Some("control"), "a name is kept as it is");
    for name in ["size", "width", "height"] {
        let number = field(name, FieldType::Integer);
        let slider = refused(&number, set("slider", json!({})));
        assert_eq!(slider.as_deref(), Some("control"), "{name}");
        let from = |min: i64| set("number", json!({ "min": min }));
        assert_eq!(refused(&number, from(1)), None, "{name}");
        assert_eq!(refused(&number, from(2)).as_deref(), Some("control"));
    }
    // What a person writes may be held to a length, and a control that was there before is not asked again.
    let about = field("description", FieldType::Text);
    assert_eq!(
        refused(&about, set("long-text", json!({"max_length": 10}))),
        None
    );
    let mut coloured = string("type");
    set("color", json!({}))(&mut coloured);
    let look = |f: &mut Field| f.label = Some("Kind".into());
    assert_eq!(refused(&coloured, look), None);
}
