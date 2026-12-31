//! The `_not_between` filter operator.

crate::items::filter::operator::operator!("_not_between", "is not between", 105, TwoBounds, true, false,
    r#"{"views": {"_not_between": [10, 100]}}"#);
