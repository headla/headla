//! The `_starts_with` filter operator.

crate::items::filter::operator::operator!("_starts_with", "starts with", 40, One, true, true,
    r#"{"status": {"_starts_with": "Dr"}}"#);
