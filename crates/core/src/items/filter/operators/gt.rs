//! The `_gt` filter operator.

crate::items::filter::operator::operator!("_gt", "greater than", 50, One, true, true,
    r#"{"views": {"_gt": 100}}"#);
