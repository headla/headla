//! The `_is_null` filter operator.

crate::items::filter::operator::operator!("_is_null", "is empty", 70, TrueOrFalse, false, true,
    r#"{"code": {"_is_null": true}}"#);
