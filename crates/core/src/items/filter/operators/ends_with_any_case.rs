//! The `_ends_with_any_case` filter operator.

crate::items::filter::operator::operator!("_ends_with_any_case", "ends with (any case)", 115, One, true, false,
    r#"{"status": {"_ends_with_any_case": "FT"}}"#);
