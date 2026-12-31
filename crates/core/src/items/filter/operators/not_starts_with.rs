//! The `_not_starts_with` filter operator.

crate::items::filter::operator::operator!("_not_starts_with", "does not start with", 111, One, true, false,
    r#"{"status": {"_not_starts_with": "Dr"}}"#);
