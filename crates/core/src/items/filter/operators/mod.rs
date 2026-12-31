//! The filter operators: one module per operator in this folder, each with `pub static ENTRY` of a type that
//! implements `OperatorSpec`; the list is generated from the folder (`headla-registry-build`), so a new operator
//! is a new file here (and one in `headla-db` with its SQL) and edits no existing one.

use crate::items::filter::OperatorSpec;
use crate::registry::Registry;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/operators.rs"));

/// The built-in operators, as a registry of their own.
pub fn builtin() -> Registry<dyn OperatorSpec> {
    Registry::new(entries())
}

/// The built-in operators as one shared value.
pub fn shared() -> &'static Registry<dyn OperatorSpec> {
    static SHARED: OnceLock<Registry<dyn OperatorSpec>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The operators offered in the filter row of the admin, in order.
pub fn picker() -> Vec<&'static dyn OperatorSpec> {
    shared()
        .all()
        .iter()
        .copied()
        .filter(|o| o.meta().in_picker)
        .collect()
}

/// Does the operator `id` take a value? (An operator that is not known does.)
pub fn takes_value(id: &str) -> bool {
    shared().get(id).is_none_or(|o| o.meta().takes_value)
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
