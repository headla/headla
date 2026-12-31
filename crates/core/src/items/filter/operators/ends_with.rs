//! The `_ends_with` filter operator.

crate::items::filter::operator::operator!("_ends_with", "ends with", 113, One, true, false,
    r#"{"status": {"_ends_with": "ft"}}"#);
