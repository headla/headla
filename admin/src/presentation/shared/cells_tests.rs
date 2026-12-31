//! The tooltip of the two date formats (issue #532): a timestamp gives its full date and time, other text stays as written, and
//! any other value is spoken.
//!
//! A new test file: the closest test is `the_full_time_has_iso_8601_form_with_its_offset_and_the_zone` (`i18n/dates_tests.rs`),
//! which checks `dates::full` alone, without a field, a schema or the cell that the formats hand to `date_title`.

use super::*;
use crate::app::state::{FieldInfo, Schema};

fn title(v: &Value) -> String {
    let schema = Schema::default();
    let f = FieldInfo {
        kind: "timestamp".into(),
        ..FieldInfo::default()
    };
    let env = crate::i18n::env();
    date_title(&Cell {
        schema: &schema,
        f: &f,
        v,
        env: &env,
    })
}

#[test]
fn a_timestamp_gives_its_full_date_and_time() {
    assert_eq!(
        title(&Value::from("2026-11-25T09:17:59.5+00:00")),
        "2026-11-25T09:17:59.5Z UTC",
        "the fraction of the second is kept (issue #1519)"
    );
    assert_eq!(
        title(&Value::from("2026-11-25T09:17:59+00:00")),
        "2026-11-25T09:17:59Z UTC"
    );
}

#[test]
fn a_choice_is_spoken_with_the_text_of_its_field_the_same_as_the_dropdown_shows() {
    // Closest: the tests below read the same `Cell` for a date; a choice needs a field with choice texts (issue #438).
    let schema = Schema::default();
    let f = FieldInfo {
        kind: "string".into(),
        choices: vec!["in_progress".into()],
        choice_texts: vec!["Under way".into()],
        ..FieldInfo::default()
    };
    let (env, v) = (crate::i18n::env(), Value::from("in_progress"));
    let cell = Cell {
        schema: &schema,
        f: &f,
        v: &v,
        env: &env,
    };
    assert_eq!(spoken(&cell), "Under way");
    assert_eq!(
        crate::presentation::shared::choice_opts(&f)[0].label,
        "Under way"
    );
}

#[test]
fn a_text_that_is_not_a_date_stays_as_written() {
    assert_eq!(title(&Value::from("next spring")), "next spring");
}

#[test]
fn a_value_that_is_not_text_gives_its_spoken_value() {
    assert_eq!(title(&serde_json::json!(42)), "42");
    assert_eq!(title(&serde_json::json!(["a", "b"])), "a, b");
}

// Issue #995 (review). The closest test is the one above; it reads a date, and this one a list of tags in a structured-data field.
#[test]
fn a_list_of_words_is_written_as_words_and_other_data_is_not() {
    assert_eq!(
        tag_words(&serde_json::json!(["guide", "schema"])).as_deref(),
        Some("guide, schema")
    );
    assert_eq!(
        tag_words(&serde_json::json!([1, "a"])).as_deref(),
        Some("1, a")
    );
    assert_eq!(tag_words(&serde_json::json!([])), None);
    assert_eq!(tag_words(&serde_json::json!({"a": 1})), None);
    assert_eq!(tag_words(&serde_json::json!([{"a": 1}])), None);
}

// Closest test: `a_timestamp_gives_its_full_date_and_time`, which reads the tooltip; the drawn cell of a date is set apart in a language written
// from right to left (issue #1938).
#[test]
fn in_arabic_a_drawn_date_is_set_apart_from_its_words() {
    let env = crate::i18n::env();
    let words = |s: &str| date_words(s, |s| crate::i18n::dates::time(s, &env));
    crate::i18n::set_language("ar");
    let drawn = words("2026-11-25T09:17:59Z").unwrap_or_default();
    crate::i18n::set_language("en");
    assert!(
        drawn.starts_with('\u{2068}') && drawn.ends_with('\u{2069}'),
        "{drawn}"
    );
    assert_eq!(
        words("2026-11-25T09:17:59Z").as_deref(),
        Some("25 Nov 2026 at 09:17 UTC")
    );
    assert_eq!(words("not a date"), None);
}

// Closest test: `a_value_that_is_not_text_gives_its_spoken_value`, about a number without a format; this one has a unit and places (issue #1936).
#[test]
fn a_list_rounds_a_number_to_the_places_of_its_format_and_a_draft_does_not() {
    let cells = |options: Value| {
        let f = FieldInfo {
            kind: "float".into(),
            format_options: options,
            ..FieldInfo::default()
        };
        let (schema, env) = (Schema::default(), crate::i18n::env());
        let v = serde_json::json!(1234.56);
        let cell = Cell {
            schema: &schema,
            f: &f,
            v: &v,
            env: &env,
        };
        [number_cell(&cell), exact_number_cell(&cell)]
    };
    let rounded = cells(serde_json::json!({"decimals": 1, "unit": "kg"}));
    assert_eq!(rounded, ["1,234.6 kg", "1,234.56 kg"]);
    let before = cells(serde_json::json!({"unit": "€", "position": "before"}));
    assert_eq!(before, ["€1,234.56", "€1,234.56"]);
}

// Closest test: the one of `tag_words` above, about the words themselves; this is about whether they tell two lists apart (issue #1936).
#[test]
fn words_stand_for_a_list_only_when_no_other_list_reads_the_same() {
    for exact in [
        serde_json::json!(["guide", "schema"]),
        serde_json::json!(["two words"]),
    ] {
        assert!(words_are_exact(&exact), "{exact}");
    }
    let others =
        serde_json::json!([["a, b"], ["a", ""], [" a"], ["1", 1], [{"a": 1}], {"a": 1}, "a"]);
    for other in others.as_array().unwrap() {
        assert!(!words_are_exact(other), "{other}");
    }
}
