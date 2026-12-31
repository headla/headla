//! The `_lte` filter operator.

crate::items::filter::operator::operator!("_lte", "less than or equal to", 100, One, true, false,
    r#"{"views": {"_lte": 100}}"#);
