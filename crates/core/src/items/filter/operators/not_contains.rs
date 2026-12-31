//! The `_not_contains` filter operator.

crate::items::filter::operator::operator!("_not_contains", "does not contain (matching case)", 109, One, true, false,
    r#"{"status": {"_not_contains": "Draft"}}"#);
