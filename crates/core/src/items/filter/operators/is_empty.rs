//! The `_is_empty` filter operator.

crate::items::filter::operator::operator!("_is_empty", "is blank", 106, TrueOrFalse, true, false,
    r#"{"status": {"_is_empty": true}}"#);
