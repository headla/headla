//! The `_in` filter operator.

crate::items::filter::operator::operator!("_in", "is one of", 102, List, true, false,
    r#"{"status": {"_in": ["draft", "review"]}}"#);
