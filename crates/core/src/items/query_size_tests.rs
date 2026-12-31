//! How much one query may ask for (issue #1861). The closest tests are those of `query_tests.rs`, which read what a parameter means; here
//! only the number of its parts counts, at the limit and one beyond it.

use super::super::query::pairs;
use super::*;
use serde_json::json;

/// What the parser says to one parameter: nothing when it takes it.
fn said(key: &str, value: &str) -> Option<String> {
    let refused = Query::parse(&pairs(&[(key, value)])).err()?;
    assert_eq!(refused.code(), "INVALID_QUERY_PARAMETER");
    Some(refused.to_string())
}

/// `n` names, separated by commas.
fn names(n: usize) -> String {
    (0..n).map(|i| format!("f{i},")).collect()
}

#[test]
fn every_operator_is_a_condition_wherever_it_stands() {
    for (filter, count) in [
        (json!({}), 0),
        (json!({"views": 1}), 1),
        (json!({"views": {"_gte": 1, "_lte": 9}}), 2),
        (json!({"id": {"_in": [1, 2, 3]}}), 1),
        (json!({"day": {"_gte": {"_fn": "now", "offset": "-7d"}}}), 1),
        (
            json!({"author": {"name": {"_eq": "a", "_neq": "b"}, "age": 3}}),
            3,
        ),
        // A relation without a condition reads the other collection all the same.
        (json!({"author": {}}), 1),
        (json!({"author": {"name": {}}}), 1),
        (
            json!({"_and": [{"a": 1}, {"_or": [{"b": 1}, {"c": {"_eq": 1}}, {}]}], "d": 1}),
            4,
        ),
        (json!({"author": {"_or": [{"name": 1}, {"age": 2}]}}), 2),
        // What the reader of the filter refuses still counts.
        (json!({"_and": [1, 2]}), 2),
        (json!({"_or": {"a": 1, "b": 2}}), 1),
    ] {
        assert_eq!(conditions(&filter), count, "{filter}");
    }
}

#[test]
fn a_filter_holds_200_conditions_in_json_in_brackets_and_in_both_together() {
    let json = |n: usize| json!({"_or": vec![json!({"title": {"_contains": "a"}}); n]}).to_string();
    assert_eq!(said("filter", &json(200)), None);
    let refused = said("filter", &json(201)).unwrap_or_default();
    assert!(
        refused.contains("at most 200 conditions together; it has 201"),
        "{refused}"
    );
    let brackets = |n: usize| (0..n).map(|i| (format!("filter[f{i}][_eq]"), "x".to_string()));
    let read = |n: usize, more: Vec<(String, String)>| {
        Query::parse(&brackets(n).chain(more).collect::<Vec<_>>())
    };
    assert!(read(200, vec![]).is_ok());
    assert!(read(201, vec![]).is_err());
    let beside = |n: usize| vec![("filter".to_string(), json(n))];
    assert!(read(100, beside(100)).is_ok());
    assert!(read(100, beside(101)).is_err());
}

#[test]
fn a_sort_aggregates_fields_and_words_have_a_limit() {
    for (key, most, reason) in [
        ("sort", 20, "\"sort\" may name at most 20 fields."),
        (
            "aggregate[sum]",
            20,
            "\"aggregate\" may ask for at most 20 figures.",
        ),
        ("fields", 200, "\"fields\" may name at most 200 fields."),
    ] {
        assert_eq!(said(key, &names(most)), None, "{key}");
        assert_eq!(said(key, &names(most + 1)).as_deref(), Some(reason));
    }
    assert_eq!(said("search", &"a ".repeat(100)), None);
    let words = "\"search\" may have at most 100 words.";
    assert_eq!(said("search", &"a ".repeat(101)).as_deref(), Some(words));
}

/// The message of a stored filter is its own; the tests of the draft of a row policy (`headla-access`) send it through there.
#[test]
fn the_filter_of_a_row_policy_holds_200_conditions() {
    let many = |n: usize| json!({"_or": vec![json!({"title": 1}); n]});
    assert_eq!(check_policy_filter("using", &many(199)), Ok(()));
    assert_eq!(check_policy_filter("using", &many(200)), Ok(()));
    let refused = check_policy_filter("check", &many(201)).unwrap_err();
    assert_eq!(refused.code(), "INVALID_BODY");
    let said = refused.to_string();
    assert!(
        said.starts_with("\"check\" of a row policy may hold at most 200"),
        "{said}"
    );
}
