//! The `_neq` filter operator.

crate::items::filter::operator::operator!("_neq", "does not equal", 20, One, true, true,
    r#"{"status": {"_neq": "draft"}}"#);
