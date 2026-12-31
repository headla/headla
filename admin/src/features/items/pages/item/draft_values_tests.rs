//! The tests of `draft_values`: what the list of a draft reads like, with its links looked up.

use super::super::draft_links::tests::List;
use super::*;
use crate::api::fake;
use crate::components::{drawn, press_then};
use serde_json::json;

// Closest test: `a_drawn_read_only_field_keeps_its_format_and_its_help` in `read_value`, about one field with its label and lock; this is the list
// of a draft, whose keys may be no field and whose values are not the text of a form (issue #1936).
#[test]
fn a_draft_is_shown_with_every_value_whole_and_in_words() {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let mut info = CollectionInfo::of_text("posts", &["title", "status", "slug"]);
        info.fields[0].format_options = json!({"max_length": 5});
        info.fields[1].choices = vec!["published".into()];
        info.fields[1].choice_texts = vec!["Live now".into()];
        info.fields.push(FieldInfo::of_kinds("author", "m2o", &[]));
        let data = json!({"title": "A long title", "status": "published", "slug": null, "author": 7, "old_note": "Kept"});
        rsx! { List { info, data } }
    }
    let shown = drawn(app);
    let words = [
        "Title",
        "A long title",
        "Live now",
        "Slug",
        "Linked item",
        "Old note",
        "Kept",
    ];
    for text in words {
        assert!(shown.says(text), "{text}: {:?}", shown.texts);
    }
    let all = shown.texts.join("|");
    assert!(!all.contains('7'), "a key names nothing: {all}");
}

// Closest test: the one above, about texts, which the form holds as they are; these the form would turn into others (a boolean that is nothing
// is "No" there, and a date loses its offset), so what is shown would not be what goes live (issue #1936).
#[test]
fn a_draft_shows_the_value_it_holds_and_not_the_one_a_form_makes_of_it() {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let fields = [
            ("opens", "dateTime"),
            ("moved", "dateTime"),
            ("open", "boolean"),
            ("closed", "boolean"),
            ("views", "integer"),
        ];
        let fields = fields.map(|(name, kind)| FieldInfo::of_kinds(name, kind, &[]));
        // The format that a boolean gets with its control.
        let fields = fields.map(|f| FieldInfo {
            format: if f.kind == "boolean" {
                "yes-no"
            } else {
                "plain"
            }
            .into(),
            ..f
        });
        let info = CollectionInfo {
            fields: fields.into(),
            ..CollectionInfo::default()
        };
        let data = json!({"opens": "2026-01-31T04:00:00Z", "moved": "2026-01-31T10:30:00+06:30", "open": true, "closed": null, "views": 3});
        rsx! { List { info, data } }
    }
    let shown = drawn(app);
    // The dash of "Closed" is a fixed part of the page, so it is not among the texts that were filled in; a "No" would be.
    let want = [
        ("Opens", "31 Jan 2026 at 04:00 UTC"),
        ("Moved", "2026-01-31T10:30:00+06:30"),
        ("Open", "Yes"),
        ("Closed", ""),
        ("Views", "3"),
    ];
    let want = want.map(|(label, value)| [label, value]).concat();
    let want: Vec<&str> = want.into_iter().filter(|t| !t.is_empty()).collect();
    assert_eq!(shown.texts, want);
}

// Closest test: the first one, whose draft holds something the person may read.
#[test]
fn a_draft_of_which_nothing_is_shown_draws_no_empty_box() {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let info = CollectionInfo::of_text("posts", &["title"]);
        rsx! { DraftValues { info, draft: Draft::default(), names: None, testid: "draft-values" } }
    }
    let shown = drawn(app);
    assert!(shown.texts.is_empty(), "{:?}", shown.texts);
}

// Closest test: `a_draft_is_shown_with_every_value_whole_and_in_words`, which draws once and asks for nothing.
#[test]
fn the_labels_of_linked_items_are_asked_for_only_where_the_draft_holds_a_link() {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let link = |name: &str, to: &str| FieldInfo {
            related: Some(to.into()),
            ..FieldInfo::of_kinds(name, "m2o", &[])
        };
        let info = CollectionInfo {
            fields: vec![link("author", "people"), link("place", "cities")],
            ..CollectionInfo::default()
        };
        rsx! { List { info, data: json!({"place": 7}) } }
    }
    fake::asked();
    fake::answer(200, json!({"data": [{"id": 7}]}));
    assert!(press_then(app, 0, || ()).is_some());
    let asked: Vec<String> = fake::asked().into_iter().map(|a| a.path).collect();
    assert!(
        asked.len() == 1 && asked[0].starts_with("/items/cities"),
        "{asked:?}"
    );
}

/// A kind of field, its format with the options, a value, and what the draft shows for it.
type Case = (&'static str, &'static str, Value, Value, &'static str);

/// Formats that leave a part of a value out in a list.
#[rustfmt::skip]
fn cut_short() -> [Case; 11] {
    [
        ("dateTime", "formatted-date", json!({"style": "date"}), json!("2026-01-31T09:30:00Z"), "31 Jan 2026 at 09:30 UTC"),
        ("dateTime", "formatted-date", json!({"style": "time"}), json!("2026-01-31T09:30:15Z"), "31 Jan 2026 at 09:30:15 UTC"),
        ("dateTime", "relative-date", json!({"date_after_days": 7}), json!("2020-01-31T09:30:00Z"), "31 Jan 2020 at 09:30 UTC"),
        ("dateTime", "plain", json!({}), json!("2026-01-31T09:30:15.123456Z"), "2026-01-31T09:30:15.123456Z UTC"),
        ("float", "number-with-unit", json!({"decimals": 0, "unit": "kg"}), json!("19.99"), "19.99 kg"),
        ("float", "currency", json!({"decimals": 0, "currency": "EUR"}), json!("19.995"), "EUR 19.995"),
        ("float", "currency", json!({"currency": "EUR"}), json!(5), "EUR 5.00"),
        ("float", "plain", json!({}), json!("1234.50"), "1,234.50"),
        ("integer", "plain", json!({}), json!(9_007_199_254_740_993_i64), "9,007,199,254,740,993"),
        ("integer", "number-with-unit", json!({"decimals": 1, "unit": "pcs"}), json!(12), "12 pcs"),
        // The people are not read here: a blank would say nothing about who goes live.
        ("uuid", "user-name", json!({}), json!("0190c5a0-0000-7000-8000-000000000001"), "0190c5a0-0000-7000-8000-000000000001"),
    ]
}

// Closest test: `a_draft_is_shown_with_every_value_whole_and_in_words`, at the limit of its length, whose only format with a cut is that of a text.
#[test]
fn a_format_that_leaves_a_part_of_a_value_out_does_not_in_a_draft() {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let fields = cut_short().into_iter().zip('a'..);
        let fields = fields.map(|((kind, format, format_options, ..), name)| FieldInfo {
            format: format.into(),
            format_options,
            ..FieldInfo::of_kinds(&name.to_string(), kind, &[])
        });
        let info = CollectionInfo {
            fields: fields.collect(),
            ..CollectionInfo::default()
        };
        let values = cut_short().into_iter().zip('a'..);
        let data = values.map(|((.., value, _), name)| (name.to_string(), value));
        rsx! { List { info, data: Value::Object(data.collect()) } }
    }
    let shown = drawn(app).texts;
    let values: Vec<&String> = shown.iter().skip(1).step_by(2).collect();
    assert_eq!(values, cut_short().map(|case| case.4));
}

// Closest test: `a_format_that_leaves_a_part_of_a_value_out_does_not_in_a_draft`, about the formats; this is about the controls: the preview of a
// Markdown text shows the words of a link and of a picture and not where they lead, and tags are joined.
#[test]
fn a_control_does_not_shorten_the_value_of_a_draft() {
    const BODY: &str = "![A cat](/files/cat.png)\n\nRead [the guide](javascript:alert(1)).";
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let mut info = CollectionInfo::of_text("posts", &["body", "gone", "none"]);
        for field in &mut info.fields {
            field.control = "markdown".into();
        }
        let tags = ["joined", "words"].map(|name| FieldInfo {
            control: "tags".into(),
            format: "plain".into(),
            ..FieldInfo::of_kinds(name, "json", &[])
        });
        info.fields.extend(tags);
        let data = json!({"body": BODY, "gone": "", "none": null, "joined": ["a, b"], "words": ["a", "b"]});
        rsx! { List { info, data } }
    }
    let shown = drawn(app).texts;
    // The dash of "None" is a fixed part of the page, so it is not among the texts that were filled in.
    let want = [
        "Body",
        BODY,
        "Gone",
        "Empty text",
        "None",
        "Joined",
        r#"["a, b"]"#,
        "Words",
        "a, b",
    ];
    assert_eq!(shown, want);
}
