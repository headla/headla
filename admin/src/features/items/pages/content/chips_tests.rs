//! Tests of how a filter reads in its chip: the words of the field and of the condition, never the keys, and the units the row is made of.

use super::*;

fn field(name: &str, kind: &str, choices: &[&str]) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        kind: kind.into(),
        choices: choices.iter().map(|c| c.to_string()).collect(),
        ..FieldInfo::default()
    }
}

fn info() -> CollectionInfo {
    CollectionInfo {
        fields: vec![
            field("status", "string", &["draft", "published"]),
            FieldInfo {
                choice_texts: vec!["Still going".into(), String::new()],
                ..field("stage", "string", &["in_progress", "done_ok"])
            },
            field("title", "string", &[]),
            field("views", "integer", &[]),
            field("published_on", "dateTime", &[]),
            field("featured", "boolean", &[]),
            field("author", "m2o", &[]),
        ],
        ..CollectionInfo::default()
    }
}

fn say(f: &Filter) -> String {
    let authors: Relations = HashMap::from([(
        "author".to_string(),
        vec![("1".to_string(), "Mara Lindqvist".to_string())],
    )]);
    chip_text(f, &info(), &authors)
}

#[test]
fn a_chip_reads_in_the_words_of_the_field_and_the_condition() {
    let v = |items: &[&str]| -> Vec<String> { items.iter().map(|s| s.to_string()).collect() };
    assert_eq!(
        say(&Filter::of("status", "_eq", &v(&["draft"]), 0)),
        "Status is Draft"
    );
    assert_eq!(
        say(&Filter::of("status", "_in", &v(&["draft", "published"]), 0)),
        "Status is any of Draft, Published"
    );
    // A choice reads as in the dropdown: the text the person typed, else the value as words (issue #438).
    assert_eq!(
        say(&Filter::of(
            "stage",
            "_in",
            &v(&["in_progress", "done_ok"]),
            0
        )),
        "Stage is any of Still going, Done ok"
    );
    assert_eq!(
        say(&Filter::of("views", "_between", &v(&["1", "9"]), 0)),
        "Views from 1 to 9"
    );
    assert_eq!(
        say(&Filter::of("views", "_gt", &v(&["5"]), 0)),
        "Views over 5"
    );
    assert_eq!(
        say(&Filter::of("published_on", LAST_DAYS, &v(&["7"]), 0)),
        "Published in the last 7 days"
    );
    assert_eq!(
        say(&Filter::of("published_on", "_lt", &v(&["2026-11-01"]), 0)),
        "Published before 2026-11-01"
    );
    assert_eq!(
        say(&Filter::of("featured", "_eq", &v(&["true"]), 0)),
        "Featured is Yes"
    );
    assert_eq!(
        say(&Filter::of("author", "_eq", &v(&["1"]), 0)),
        "Author is Mara Lindqvist"
    );
    // An item the person may not read is not among the choices, and the chip keeps its id (issue #1121).
    assert_eq!(
        say(&Filter::of("author", "_eq", &v(&["302"]), 0)),
        "Author is 302"
    );
    assert_eq!(
        say(&Filter::of("author", "_is_null", &[], 0)),
        "Author is empty"
    );
    // A filter that came in the address with an operator the builder has no words for still reads, and a made-up field is shown as it is.
    assert_eq!(
        say(&Filter::of("views", "_gte", &v(&["5"]), 0)),
        "Views greater than or equal to 5"
    );
    // Issue #239: that operator's name is in the language of the admin, from the server's own catalogue in `headla-core`.
    crate::i18n::set_language("ar");
    let arabic = say(&Filter::of("views", "_gte", &v(&["5"]), 0));
    crate::i18n::set_language("en");
    assert!(arabic.contains("أكبر من أو يساوي"), "{arabic}");
    assert_eq!(say(&Filter::of("nope", "_eq", &v(&["x"]), 0)), "nope");
}

// The closest test is `a_chip_reads_in_the_words_of_the_field_and_the_condition`; it cannot be extended because it is at the limit of lines.
#[test]
fn a_chip_names_a_linked_item_whose_key_the_address_spells_another_way() {
    let v = ["001".to_string(), " 1".to_string(), "302".to_string()];
    assert_eq!(
        say(&Filter::of("author", "_eq", &v[..1], 0)),
        "Author is Mara Lindqvist"
    );
    assert_eq!(
        say(&Filter::of("author", "_in", &v, 0)),
        "Author is any of Mara Lindqvist, 302"
    );
}

// The closest test is `a_chip_reads_in_the_words_of_the_field_and_the_condition`; it cannot be extended because it is about the words of one
// filter, and this is about the chip of several (alternatives are one chip, with the words of the condition said once; issue #339).
#[test]
fn alternatives_of_one_field_are_one_chip_and_words_typed_are_in_quotes() {
    let v = |s: &str| vec![s.to_string()];
    let state = vec![
        Filter::of("status", "_eq", &v("draft"), 1),
        Filter::of("status", "_eq", &v("archived"), 1),
        Filter::of("title", "_contains_any_case", &v("zzzz"), 0),
        Filter::of("views", "_lt", &v("5"), 2),
        Filter::of("status", "_eq", &v("draft"), 2),
    ];
    let none = Relations::new();
    let said = |unit: &[usize]| unit_text(&state, unit, &info(), &none);
    assert_eq!(said(&[0, 1]), "Status is Draft or Archived");
    assert_eq!(said(&[2]), "Title contains “zzzz”");
    assert_eq!(
        said(&[3, 4]),
        "Views under 5 or Status is Draft",
        "other fields are each in full"
    );
}

// The closest test is `a_chip_reads_in_the_words_of_the_field_and_the_condition`; it cannot be extended because it reads chips, and this is about
// which chips make one unit (a group of alternatives is shown together).
#[test]
fn alternatives_are_shown_together_at_the_place_of_the_first() {
    let f = |or: u8| Filter::of("views", "_eq", &["1".to_string()], or);
    let state = vec![f(0), f(2), f(0), f(2), f(1)];
    assert_eq!(units(&state), vec![vec![0], vec![1, 3], vec![2], vec![4]]);
    assert!(units(&[]).is_empty());
}

// The closest test is `alternatives_of_one_field_are_one_chip_and_words_typed_are_in_quotes`; it cannot be extended because it reads English,
// where a name has no marks (issue #1324).
#[test]
fn a_chip_sets_the_field_and_the_values_apart_in_arabic() {
    let f = |field: &str, op: &str, values: &[&str], or: u8| {
        let values: Vec<String> = values.iter().map(|v| v.to_string()).collect();
        Filter::of(field, op, &values, or)
    };
    let state = vec![
        f("status", "_eq", &["draft"], 1),
        f("status", "_eq", &["archived"], 1),
        f("views", "_between", &["1", "9"], 0),
        f("status", "_neq", &["draft"], 0),
        f("published_on", LAST_DAYS, &["7"], 0),
    ];
    let none = Relations::new();
    crate::i18n::set_language("ar");
    let said =
        [&[0usize, 1][..], &[2], &[3], &[4]].map(|unit| unit_text(&state, unit, &info(), &none));
    crate::i18n::set_language("en");
    let parts: [&[&str]; 4] = [
        &["Status", "Draft", "Archived"],
        &["Views", "1", "9"],
        &["Status", "Draft"],
        &["Published"],
    ];
    for (words, parts) in said.iter().zip(parts) {
        for part in parts {
            assert!(
                words.contains(&format!("\u{2068}{part}\u{2069}")),
                "{part}: {words}"
            );
        }
    }
}
