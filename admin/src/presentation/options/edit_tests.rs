//! Tests of the option inputs: which controls and formats have options, how typed text becomes an
//! option, and how options are put and taken away.

use super::*;
use headla_core::presentation::{controls, formats, OptionKind};
use headla_core::LINK_PREFIXES;

#[test]
fn every_control_and_format_of_the_core_has_its_options_listed() {
    let with_options = [
        "text",
        "slug",
        "long-text",
        "markdown",
        "rich-text",
        "dropdown",
        "dropdown-multiple",
        "radio",
        "checkboxes",
        "toggle",
        "slider",
        "number",
        "color",
        "date",
        "time",
        "datetime",
        "tags",
        "relation",
        "list-picker",
        "tag-picker",
        "linked-item",
        "image",
        "file",
        "code",
        "user",
    ];
    for c in controls::shared().all() {
        assert!(with_options.contains(&c.id()), "{}", c.id());
        assert!(!c.options().is_empty(), "{} has options", c.id());
    }
    // Since issue #249 every format has options of its own (plain and relative-date had none).
    for f in formats::shared().all() {
        assert!(!f.options().is_empty(), "{}", f.id());
    }
}

#[test]
fn typed_text_becomes_an_option_or_nothing_or_an_error() {
    let layouts: &'static [&'static str] = &["vertical", "horizontal"];
    assert_eq!(read(OptionKind::Int, " 12 "), Ok(Some(json!(12))));
    assert_eq!(read(OptionKind::Int, ""), Ok(None));
    assert!(read(OptionKind::Int, "-1").is_err() && read(OptionKind::Int, "1.5").is_err());
    assert_eq!(read(OptionKind::Number, "-0.5"), Ok(Some(json!(-0.5))));
    assert!(read(OptionKind::Number, "-").is_err());
    assert_eq!(read(OptionKind::Text, ""), Ok(None));
    assert_eq!(
        read(OptionKind::Text, "Type here"),
        Ok(Some(json!("Type here")))
    );
    assert_eq!(
        read(OptionKind::List, "a, b,, c"),
        Ok(Some(json!(["a", "b", "c"])))
    );
    assert_eq!(
        read(OptionKind::Pick(layouts), "horizontal"),
        Ok(Some(json!("horizontal")))
    );
    assert_eq!(
        read(OptionKind::Pick(&LINK_PREFIXES), ""),
        Ok(Some(json!(""))),
        "the empty prefix is a choice"
    );
}

#[test]
fn options_are_put_and_taken_away_and_a_colour_of_grey_is_no_entry() {
    let mut o = Value::Null;
    put(&mut o, "rows", Some(json!(8)));
    put(&mut o, "placeholder", Some(json!("x")));
    put(&mut o, "placeholder", None);
    assert_eq!(o, json!({"rows": 8}));
    let colors = with_colour(&json!({}), "live", "green");
    assert_eq!(colors, json!({"live": "green"}));
    assert_eq!(with_colour(&colors, "live", "grey"), json!({}));
    assert_eq!(text_of(OptionKind::List, &json!(["a", "b"])), "a, b");
    assert_eq!(text_of(OptionKind::Int, &json!(5)), "5");
    assert_eq!(text_of(OptionKind::Text, &Value::Null), "");
    assert_eq!(pick_label("icon"), "Icon");
    assert_eq!(pick_label("https://"), "https://");
    assert_eq!(pick_label(""), "(none)");
}

#[test]
fn every_pick_option_of_the_core_has_words_to_pick_from() {
    let all = controls::shared()
        .all()
        .iter()
        .flat_map(|c| c.options().iter())
        .chain(
            formats::shared()
                .all()
                .iter()
                .flat_map(|f| f.options().iter()),
        );
    let mut picks = 0;
    for spec in all {
        if let OptionKind::Pick(list) = spec.kind {
            picks += 1;
            assert!(!list.is_empty(), "{}", spec.key);
            // Issue #249: a choice is shown in words, never as its lower-case key.
            for word in list
                .iter()
                .filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphabetic()))
            {
                let shown = pick_label(word);
                assert!(
                    shown.starts_with(|c: char| c.is_uppercase()),
                    "{}: {shown}",
                    spec.key
                );
            }
        }
    }
    assert_eq!(
        picks, 8,
        "layout twice, language, style, position, prefix, yes-no display, people offered"
    );
}
