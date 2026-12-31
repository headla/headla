//! The `_not_in` filter operator.

crate::items::filter::operator::operator!("_not_in", "is none of", 103, List, true, false,
    r#"{"status": {"_not_in": ["draft", "review"]}}"#);
