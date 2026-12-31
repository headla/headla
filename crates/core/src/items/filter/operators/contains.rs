//! The `_contains` filter operator.

crate::items::filter::operator::operator!("_contains", "contains (matching case)", 108, One, true, false,
    r#"{"status": {"_contains": "Draft"}}"#);
