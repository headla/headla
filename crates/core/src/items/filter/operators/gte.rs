//! The `_gte` filter operator.

crate::items::filter::operator::operator!("_gte", "greater than or equal to", 101, One, true, false,
    r#"{"views": {"_gte": 100}}"#);
