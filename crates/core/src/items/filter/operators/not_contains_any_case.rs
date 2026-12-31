//! The `_not_contains_any_case` filter operator.

crate::items::filter::operator::operator!("_not_contains_any_case", "does not contain", 110, One, true, false,
    r#"{"status": {"_not_contains_any_case": "draft"}}"#);
