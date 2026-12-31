//! The `_not_ends_with` filter operator.

crate::items::filter::operator::operator!("_not_ends_with", "does not end with", 114, One, true, false,
    r#"{"status": {"_not_ends_with": "ft"}}"#);
