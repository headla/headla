//! The `_contains_any_case` filter operator.

crate::items::filter::operator::operator!("_contains_any_case", "contains", 30, One, true, true,
    r#"{"status": {"_contains_any_case": "draft"}}"#);
