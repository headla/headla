//! The `_not_empty` filter operator.

crate::items::filter::operator::operator!("_not_empty", "is not blank", 107, TrueOrFalse, true, false,
    r#"{"status": {"_not_empty": true}}"#);
