//! The `_eq_any_case` filter operator.

crate::items::filter::operator::operator!("_eq_any_case", "equals (any case)", 116, One, true, false,
    r#"{"status": {"_eq_any_case": "DRAFT"}}"#);
