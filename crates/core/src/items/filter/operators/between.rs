//! The `_between` filter operator.

crate::items::filter::operator::operator!("_between", "is between", 104, TwoBounds, true, false,
    r#"{"views": {"_between": [10, 100]}}"#);
