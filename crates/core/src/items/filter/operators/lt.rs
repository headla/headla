//! The `_lt` filter operator.

crate::items::filter::operator::operator!("_lt", "less than", 60, One, true, true,
    r#"{"views": {"_lt": 100}}"#);
