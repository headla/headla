//! The SQL of the filter operators: one module per operator in this folder, each with `pub static ENTRY` of a
//! type that implements `OperatorSql`; the list is generated from the folder (`headla-registry-build`), so a new
//! operator is a new file here (and one in `headla-core` that describes it) and edits no existing one.

use crate::query::operator::OperatorSql;
use headla_core::Registry;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/operators.rs"));

/// The built-in operators, as a registry of their own.
pub fn builtin() -> Registry<dyn OperatorSql> {
    Registry::new(entries())
}

/// The built-in operators as one shared value.
pub fn shared() -> &'static Registry<dyn OperatorSql> {
    static SHARED: OnceLock<Registry<dyn OperatorSql>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
