//! The `_neq_any_case` filter operator.

crate::items::filter::operator::operator!("_neq_any_case", "does not equal (any case)", 117, One, true, false,
    r#"{"status": {"_neq_any_case": "DRAFT"}}"#);
