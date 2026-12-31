//! Tests of the rule that a query parameter with one value is given once. The closest tests are those of the items query
//! (`query_tests.rs`); they cannot be extended, because `Query::parse` reads the parameters of one query and this rule is asked before
//! any reader, for the parameters of every route.

use super::refuse_repeated;
use crate::error::ApiError;
use crate::items::{pairs, Query};
use serde_json::json;

/// The parameter the refusal of `list` names; none when the query passes.
fn refused(list: &[(&str, &str)]) -> Option<String> {
    match refuse_repeated(&pairs(list)) {
        Ok(()) => None,
        Err(ApiError::InvalidQuery(m)) => Some(m.to_string()),
        Err(other) => panic!("another error: {other:?}"),
    }
}

#[test]
fn a_second_value_of_a_single_parameter_is_refused_and_named() {
    for name in [
        "limit",
        "offset",
        "page",
        "after",
        "search",
        "locale",
        "filter",
        "filter[slug][_eq]",
        "filter[author][name][_eq]",
        "user",
        "state",
        "format",
        "a-name-no-route-knows",
    ] {
        let said = Some(format!("\"{name}\" may be given only once."));
        assert_eq!(refused(&[(name, "1"), (name, "2")]), said);
        let apart = [(name, "1"), ("sort", "id"), (name, "1")];
        assert_eq!(refused(&apart), said, "the same value, not side by side");
        assert_eq!(refused(&[(name, "1"), ("sort", "id")]), None, "{name}");
    }
}

#[test]
fn another_spelling_of_the_same_filter_is_the_same_parameter() {
    // The reader of the brackets takes both for `filter[slug][_eq]`, so the second would replace the first.
    for spelling in ["filter[slug][_eq", "filter[slug]][_eq]"] {
        let said = Some(format!("\"{spelling}\" may be given only once."));
        let two = [("filter[slug][_eq]", "a"), (spelling, "b")];
        assert_eq!(refused(&two), said);
    }
}

#[test]
fn a_filter_on_a_part_of_the_path_of_another_is_refused_in_both_orders() {
    // One of the two would replace the other in the tree of the filter.
    let said = "\"filter[slug]\" and \"filter[slug][_eq]\" cannot be used together.";
    let (short, long) = (("filter[slug]", "a"), ("filter[slug][_eq]", "b"));
    let between = ("filter[slug_old][_eq]", "c");
    assert_eq!(refused(&[short, between, long]).as_deref(), Some(said));
    assert_eq!(refused(&[long, between, short]).as_deref(), Some(said));
    // Names that only begin alike are two fields.
    assert_eq!(refused(&[short, between]), None);
}

#[test]
fn different_filters_and_a_filter_in_both_forms_stay_allowed() {
    let both = [
        ("filter", r#"{"status":{"_eq":"published"}}"#),
        ("filter[views][_gte]", "1"),
        ("filter[views][_lte]", "9"),
        ("filter[slug][_eq]", "a"),
    ];
    assert_eq!(refused(&both), None);
    // Issue #1581: a filter in brackets that is too deep is refused here too, so on every route; one at the limit passes.
    let deep = |n: usize| format!("filter{}", "[a]".repeat(n));
    assert_eq!(refused(&[(&deep(127), "x")]), None);
    let said = "\"filter\" may have at most 127 parts in brackets.";
    assert_eq!(refused(&[(&deep(128), "x")]).as_deref(), Some(said));
}

#[test]
fn repeated_lists_pass_and_add_up() {
    let lists = pairs(&[
        ("sort", "-views"),
        ("sort", "title"),
        ("sort[]", "id"),
        ("sort[]", "slug"),
        ("fields", "id"),
        ("fields", "title"),
        ("fields[]", "slug"),
        ("fields[]", "views"),
        ("count", "all"),
        ("count", "matching"),
        ("aggregate[sum]", "views"),
        ("aggregate[sum]", "id"),
        ("aggregate", r#"{"min":["views"]}"#),
        ("aggregate", r#"{"max":["views"]}"#),
        ("rights", "update"),
        ("rights", "delete"),
    ]);
    assert!(refuse_repeated(&lists).is_ok());
    let q = Query::parse(&lists).unwrap_or_default();
    assert_eq!(q.sort, ["-views", "title", "id", "slug"]);
    assert_eq!(q.fields, ["id", "title", "slug", "views"]);
    assert_eq!(q.count, ["all", "matching"]);
    assert_eq!(
        json!(q.aggregate),
        json!([
            ["sum", "views"],
            ["sum", "id"],
            ["min", "views"],
            ["max", "views"]
        ])
    );
}

#[test]
fn a_name_that_only_begins_like_a_list_is_not_one() {
    for name in ["sorted", "aggregated", "aggregates[sum]", "count[]"] {
        assert!(refused(&[(name, "a"), (name, "b")]).is_some(), "{name}");
    }
}
