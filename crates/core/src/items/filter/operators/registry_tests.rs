//! Tests of the operator registry: the ids of the filter language, the order of the admin's filter row.

use super::*;
use crate::items::filter::ValueShape;
use serde_json::Value;

const IDS: [&str; 26] = [
    "_between",
    "_contains",
    "_is_empty",
    "_ends_with",
    "_eq",
    "_gt",
    "_gte",
    "_contains_any_case",
    "_eq_any_case",
    "_ends_with_any_case",
    "_in",
    "_starts_with_any_case",
    "_lt",
    "_lte",
    "_not_between",
    "_not_contains",
    "_not_empty",
    "_neq",
    "_not_ends_with",
    "_neq_any_case",
    "_not_contains_any_case",
    "_not_in",
    "_not_null",
    "_not_starts_with",
    "_is_null",
    "_starts_with",
];

#[test]
fn every_operator_of_the_filter_language_is_registered_once() {
    let mut ids: Vec<&str> = shared().ids().collect();
    ids.sort_unstable();
    let mut want = IDS.to_vec();
    want.sort_unstable();
    assert_eq!(ids, want);
    assert!(shared().duplicate_ids().is_empty());
    assert!(ids.iter().all(|id| id.starts_with('_')));
}

#[test]
fn the_filter_row_of_the_admin_offers_eight_operators_in_their_order() {
    let row: Vec<(&str, &str)> = picker().iter().map(|o| (o.id(), o.meta().label)).collect();
    assert_eq!(
        row,
        [
            ("_eq", "equals"),
            ("_neq", "does not equal"),
            ("_contains_any_case", "contains"),
            ("_starts_with", "starts with"),
            ("_gt", "greater than"),
            ("_lt", "less than"),
            ("_is_null", "is empty"),
            ("_not_null", "is not empty"),
        ]
    );
}

#[test]
fn only_is_empty_and_is_not_empty_take_no_value() {
    for id in ["_is_null", "_not_null"] {
        assert!(!takes_value(id), "{id}");
    }
    for id in [
        "_eq",
        "_in",
        "_between",
        "_contains_any_case",
        "_is_empty",
        "_not_empty",
        "_unknown",
    ] {
        assert!(takes_value(id), "{id}");
    }
}

#[test]
fn the_operators_have_headlas_own_names_and_the_short_forms_are_gone() {
    for id in [
        "_not_in",
        "_is_null",
        "_not_null",
        "_is_empty",
        "_not_empty",
        "_not_between",
        "_not_contains",
        "_contains_any_case",
        "_not_contains_any_case",
        "_starts_with_any_case",
        "_not_starts_with",
        "_not_ends_with",
        "_ends_with_any_case",
        "_eq_any_case",
        "_neq_any_case",
    ] {
        assert!(shared().get(id).is_some(), "{id} is an operator");
    }
    // The short forms are not operators any more and there is no alias for them: `crates/arch/tests/api_names.rs` builds
    // their ids from pieces, so no file writes the old spellings, and holds this registry to them (issue #533).
}

#[test]
fn the_page_about_the_names_of_the_api_lists_every_operator() {
    let page = include_str!("../../../../../../docs/api-names.md");
    for id in shared().ids() {
        assert!(
            page.contains(&format!("`{id}`")),
            "docs/api-names.md does not list {id}"
        );
    }
}

/// Closest test: `the_example_of_each_variable_names_that_variable` in the registry of the variables. It cannot be extended: it looks for
/// a variable in the value, and an operator is the key above it, whose value has the declared shape (issue #1811).
#[test]
fn the_example_of_each_operator_uses_that_operator_with_a_value_of_its_shape() {
    for operator in shared().all() {
        let meta = operator.meta();
        let filter: Value = serde_json::from_str(meta.example).unwrap_or_default();
        let used: Vec<(&String, &Value)> = filter
            .as_object()
            .into_iter()
            .flat_map(|fields| fields.values())
            .filter_map(Value::as_object)
            .flatten()
            .collect();
        let [(id, value)] = used[..] else {
            panic!("one operator in one example: {}", meta.example);
        };
        assert_eq!(id, operator.id(), "{}", meta.example);
        let two = value.as_array().is_some_and(|bounds| bounds.len() == 2);
        let (fits, about) = match meta.value {
            ValueShape::One => (!value.is_array() && !value.is_boolean(), "one value"),
            ValueShape::List => (value.is_array(), "a list of values"),
            ValueShape::TwoBounds => (two, "exactly two values"),
            ValueShape::TrueOrFalse => (value.is_boolean(), "`true` or `false`"),
        };
        assert!(fits, "{:?}: {}", meta.value, meta.example);
        let said = meta.value.about();
        assert!(said.contains(about), "{:?}: {said}", meta.value);
    }
}
