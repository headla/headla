//! Tests of the filter builder's state: it becomes the filter JSON of the API, and the JSON becomes the state again.

use super::*;
use serde_json::json;

fn day() -> Date {
    Date::new(2026, 11, 30).unwrap_or(Date::from_days(0))
}

fn one(field: &str, op: &str, value: &str, or: u8) -> Filter {
    let values: Vec<String> = if value.is_empty() {
        vec![]
    } else {
        vec![value.into()]
    };
    Filter::of(field, op, &values, or)
}

#[test]
fn the_conditions_are_anded_and_the_alternatives_are_one_or_group() {
    let state = vec![
        one("status", "_eq", "draft", 0),
        one("views", "_lt", "50", 1),
        one("views", "_gt", "900", 1),
        one("title", "_contains_any_case", "api", 0),
    ];
    assert_eq!(
        to_json(&state, day()),
        json!({"_and": [
            {"status": {"_eq": "draft"}},
            {"_or": [{"views": {"_lt": "50"}}, {"views": {"_gt": "900"}}]},
            {"title": {"_contains_any_case": "api"}},
        ]})
    );
    assert_eq!(to_json(&[], day()), json!({"_and": []}));
}

#[test]
fn a_filter_is_read_back_into_the_same_conditions() {
    let state = vec![
        one("status", "_eq", "draft", 0),
        one("views", "_lt", "50", 1),
        one("views", "_gt", "900", 1),
        Filter::of(
            "published_on",
            "_between",
            &["2026-01-01".into(), "2026-02-01".into()],
            0,
        ),
        Filter::of("status", "_in", &["draft".into(), "archived".into()], 0),
        one("author", "_is_null", "", 0),
    ];
    assert_eq!(from_json(&to_json(&state, day())), state);
}

#[test]
fn a_condition_that_takes_no_value_is_written_true_and_a_range_has_two_bounds() {
    let json = to_json(&[one("author", "_not_null", "", 0)], day());
    assert_eq!(json, json!({"_and": [{"author": {"_not_null": true}}]}));
    let range = Filter::of("views", "_between", &["1".into(), "9".into()], 0);
    assert_eq!(
        range.condition(day()),
        json!({"views": {"_between": ["1", "9"]}})
    );
    assert_eq!(range.values(), ["1", "9"]);
    assert!(one("a", "_is_null", "", 0).values().is_empty());
}

#[test]
fn the_last_days_count_back_from_the_day_the_filter_is_sent() {
    let last = one("published_on", LAST_DAYS, "7", 0);
    assert_eq!(
        last.condition(day()),
        json!({"published_on": {"_gte": "2026-11-23"}})
    );
    // The API only has the operators it has had: the days become a date, and come back as "greater than or equal to".
    let back = from_json(&to_json(&[last], day()));
    assert_eq!(back, vec![one("published_on", "_gte", "2026-11-23", 0)]);
}

#[test]
fn a_filter_someone_else_wrote_is_read_as_far_as_the_builder_can_show_it() {
    let written = json!({"_and": [
        {"_and": [{"status": {"_neq": "draft"}}]},
        {"views": {"_gte": 5, "_lte": 9}},
        {"title": "x"},
        {"author": {"name": {"_eq": "Mara"}}},
    ]});
    let state = from_json(&written);
    let ops: Vec<(&str, &str, &str)> = state
        .iter()
        .map(|f| (f.field.as_str(), f.op.as_str(), f.value.as_str()))
        .collect();
    assert_eq!(
        ops,
        [
            ("status", "_neq", "draft"),
            ("views", "_gte", "5"),
            ("views", "_lte", "9"),
            ("title", "_eq", "x"),
        ],
        "a relational filter has no condition of its own"
    );
    assert!(from_json(&json!("nonsense")).is_empty());
}

/// Issue #1861. New test: the others read what a filter means; here only its length in the address counts. The closest one,
/// `many_keys_are_read_with_addresses_the_server_takes` (`features/items/api.rs`), splits the keys of an item, and a filter cannot be split.
#[test]
fn the_longest_filter_a_person_can_add_fits_in_an_address() {
    let keys: Vec<String> = (0..200).map(|i| format!("k{i:0>63}")).collect();
    let any_of = Filter::of("tag", "_in", &keys, 0);
    assert!(!too_long(&[]));
    assert!(
        !too_long(std::slice::from_ref(&any_of)),
        "every choice of a link"
    );
    assert!(too_long(&[any_of.clone(), any_of]));
    // The text of a filter is counted as the address writes it: `{"_and":[{"title":{"_eq":"…"}}]}` takes 69 bytes beside its value.
    let title = |text: String| [one("title", "_eq", &text, 0)];
    assert!(!too_long(&title("a".repeat(24 * 1024 - 69))));
    assert!(too_long(&title("a".repeat(24 * 1024 - 68))));
    assert!(
        too_long(&title("ي".repeat(5_000))),
        "six bytes for each letter"
    );
    let short = |n: usize| vec![one("a", "_eq", "x", 0); n];
    assert!(!too_long(&short(200)));
    assert!(
        too_long(&short(201)),
        "more conditions than a filter may hold"
    );
    let fits = to_json(&title("a".repeat(24 * 1024 - 69)), day()).to_string();
    let fields = vec!["a_long_name_of_a_field".to_string(); 200];
    let address = crate::features::items::api::query(
        &fields,
        100,
        1,
        "rust",
        None,
        serde_json::from_str(&fits).ok(),
    );
    assert!(address.len() < 32 * 1024, "{}", address.len());
}
