//! The `_starts_with_any_case` filter operator.

crate::items::filter::operator::operator!("_starts_with_any_case", "starts with (any case)", 112, One, true, false,
    r#"{"status": {"_starts_with_any_case": "dr"}}"#);
