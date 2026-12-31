//! The `_not_null` filter operator.

crate::items::filter::operator::operator!("_not_null", "is not empty", 80, TrueOrFalse, false, true,
    r#"{"code": {"_not_null": true}}"#);
