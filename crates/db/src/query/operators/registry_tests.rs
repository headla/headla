//! Tests that the operators of the SQL side and of the description side (`headla-core`) are the same list.

use super::*;
use std::collections::BTreeSet;

#[test]
fn every_operator_has_its_sql_and_its_description() {
    let sql: BTreeSet<&str> = shared().ids().collect();
    let described: BTreeSet<&str> = headla_core::items::operators::shared().ids().collect();
    assert_eq!(sql, described);
    assert_eq!(sql.len(), 26);
    assert!(shared().duplicate_ids().is_empty());
}

#[test]
fn the_sql_and_the_description_list_the_operators_in_the_same_order() {
    let sql: Vec<&str> = shared().ids().collect();
    let described: Vec<&str> = headla_core::items::operators::shared().ids().collect();
    assert_eq!(sql, described);
}
