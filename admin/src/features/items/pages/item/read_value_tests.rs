//! The tests of `read_value`.

use super::*;
use crate::components::{drawn, Drawn};
use serde_json::json;

// The closest test is `values::tests` (the text of a saved item's fields); it cannot be extended, because it turns values into the
// text of the form, and this decides what a read-only field shows (issue #495).
#[test]
fn a_read_only_field_shows_what_is_in_the_form_now() {
    let views = FieldInfo {
        field: "views".into(),
        kind: "integer".into(),
        readonly: true,
        ..FieldInfo::default()
    };
    assert_eq!(shown_value(&views, "12"), json!(12));
    assert_eq!(
        shown_value(&views, "13"),
        json!(13),
        "a follower changes with the form"
    );
    assert_eq!(shown_value(&views, ""), Value::Null, "nothing shows a dash");
    let slug = FieldInfo {
        field: "slug".into(),
        kind: "string".into(),
        readonly: true,
        ..FieldInfo::default()
    };
    assert_eq!(shown_value(&slug, "my-title"), json!("my-title"));
    let cut = FieldInfo {
        format_options: json!({"max_length": 5}),
        ..slug.clone()
    };
    assert_eq!(
        whole(&cut).format_options.get("max_length"),
        None,
        "the form shows the whole text"
    );
    assert!(is_text(&views, false));
    assert!(
        !is_text(&FieldInfo::default(), false),
        "an editable field keeps its control"
    );
    assert!(
        is_text(&FieldInfo::default(), true),
        "a locked field is text"
    );
}

// Closest test: the one above (what a read-only field shows); it is at the 60-line limit, so the words of a read page are their own test.
#[test]
fn a_read_page_shows_the_label_of_a_linked_item() {
    let link = FieldInfo {
        kind: "m2o".into(),
        ..FieldInfo::default()
    };
    let choices = vec![("2".to_string(), "Mara Lindqvist".to_string())];
    assert_eq!(
        for_reading(&link, json!("2"), &choices),
        json!("Mara Lindqvist")
    );
    assert_eq!(
        for_reading(&link, json!("9"), &choices),
        json!("9"),
        "an unknown id stays as it is"
    );
    assert_eq!(
        for_reading(&FieldInfo::default(), json!("2"), &choices),
        json!("2"),
        "only a link is looked up"
    );
}

// Split from `a_read_only_field_shows_what_is_in_the_form_now` (the function grew past its line limit): a date and time read
// as text.
#[test]
fn a_read_only_moment_reads_as_the_lists_write_one() {
    // A date and time is the instant the form holds (typed in UTC), read like every other time (issue #109): never the raw
    // form text "2026-09-18T14:30".
    let published = FieldInfo {
        field: "published_on".into(),
        kind: "dateTime".into(),
        format: "plain".into(),
        ..FieldInfo::default()
    };
    assert_eq!(
        shown_value(&published, "2026-09-18T14:30"),
        json!("2026-09-18T14:30:00Z")
    );
    assert_eq!(whole(&published).format, "formatted-date");
    // A relative time ("3 months ago") names no day, clock or zone: the form shows the moment, as the side panel does (review of
    // issue #109); the list keeps the field's own format.
    let ago = FieldInfo {
        format: "relative-date".into(),
        format_options: json!({"within_days": 7}),
        ..published.clone()
    };
    assert_eq!(whole(&ago).format, "formatted-date");
    assert_eq!(whole(&ago).format_options, json!({}));
    let styled = FieldInfo {
        format: "formatted-date".into(),
        format_options: json!({"style": "date"}),
        ..published.clone()
    };
    assert_eq!(
        whole(&styled).format_options["style"],
        "date",
        "a chosen format stays"
    );
}

/// A read-only field with a help text, drawn as the item form draws it.
fn read_only(
    control: &'static str,
    kind: &'static str,
    format: Option<Value>,
    text: &'static str,
) -> Drawn {
    type Case = (&'static str, &'static str, Option<Value>, &'static str);
    thread_local!(static CASE: std::cell::RefCell<Option<Case>> = const { std::cell::RefCell::new(None) });
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let case = CASE.with_borrow(Clone::clone);
        let (control, kind, format, text) = case.unwrap_or_default();
        let mut f = FieldInfo {
            field: "when".into(),
            kind: kind.into(),
            control: control.into(),
            ..FieldInfo::default()
        };
        if let Some(options) = format {
            (f.format, f.format_options) = ("formatted-date".into(), options);
        }
        rsx! { ReadOnlyValue { f, text, help: "Help of the field" } }
    }
    CASE.with_borrow_mut(|c| *c = Some((control, kind, format, text)));
    drawn(app)
}

// Closest test: the one above (what `whole` makes of a format) cannot be extended because it draws nothing: a control that writes its
// own text goes past the format, and past the help text, only in the drawn field (review of issue #269).
#[test]
fn a_drawn_read_only_field_keeps_its_format_and_its_help() {
    let moment = "2026-09-18T14:30";
    let day = read_only(
        "datetime",
        "dateTime",
        Some(json!({"style": "date"})),
        moment,
    );
    assert!(
        day.texts.iter().any(|t| t.contains("2026"))
            && !day.texts.iter().any(|t| t.contains("14:30")),
        "a format of the day alone shows no time: {:?}",
        day.texts
    );
    let whole = read_only("datetime", "dateTime", None, moment);
    assert!(
        whole.texts.iter().any(|t| t.contains("14:30")),
        "{:?}",
        whole.texts
    );
    let tags = read_only("tags", "json", None, r#"["guide","schema"]"#);
    assert!(tags.says("guide, schema"), "{:?}", tags.texts);
    for field in [day, whole, tags, read_only("tags", "json", None, "")] {
        assert!(field.says("Help of the field"), "{:?}", field.texts);
    }
    let markdown = read_only("markdown", "text", None, "Some text");
    assert!(
        !markdown.says("Help of the field"),
        "how to write Markdown is for editing"
    );
}
