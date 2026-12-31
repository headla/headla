//! The `_eq` filter operator.

crate::items::filter::operator::operator!("_eq", "equals", 10, One, true, true,
    r#"{"status": {"_eq": "draft"}}"#);
