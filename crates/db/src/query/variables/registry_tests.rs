//! Tests that the variables of the SQL side and of the description side (`headla-core`) are the same list.
//!
//! Closest test: `every_operator_has_its_sql_and_its_description` in `query/operators/registry_tests.rs`. It cannot be extended:
//! the variables are a registry of their own with their own halves.

use super::*;
use headla_core::items::variables as core;

#[test]
fn every_core_variable_has_a_database_module_and_the_reverse() {
    assert_eq!(shared().ids_apart_from(core::shared()), Vec::<&str>::new());
    assert!(shared().ids().eq(core::shared().ids()), "the same order");
}

#[test]
fn a_variable_without_its_sql_is_a_server_fault() {
    let variables: Registry<dyn VariableSql> = Registry::new(vec![&now::ENTRY]);
    let status =
        |variable: &dyn VariableSpec| sql_of(&variables, variable).err().map(|e| e.status());
    assert_eq!(status(&core::auth_uid::ENTRY), Some(500));
    assert_eq!(status(&core::now::ENTRY), None);
}
