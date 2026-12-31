//! The relation recipes of the admin (issues #197 and #4): for each the form that defines a relation and the diagram that
//! shows one. One module per kind in this folder (a file, or a folder when the kind has parts of its own), each with
//! `pub static ENTRY` of a type that implements `RelationView`; the list is generated from the folder (`build.rs`), so a new
//! recipe is a new module. The ids are the ones of `headla_core::model::recipes`, which plan the schema changes; a test
//! holds the lists together. The field editor, the relations card and the gallery draw what the recipe of the relation
//! they are given draws.

use crate::presentation::RelationView;
use headla_core::Registry;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/relations.rs"));

/// The relation views of the admin, as a registry of their own.
pub fn builtin() -> Registry<dyn RelationView> {
    Registry::new(entries())
}

/// The relation views of the admin as one shared value.
pub fn shared() -> &'static Registry<dyn RelationView> {
    static SHARED: OnceLock<Registry<dyn RelationView>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The view of a relation recipe; many-to-one for an id that is not known.
pub fn view(id: &str) -> &'static dyn RelationView {
    shared().get(id).unwrap_or(&m2o::ENTRY)
}

#[cfg(test)]
#[path = "relations_tests.rs"]
mod tests;
