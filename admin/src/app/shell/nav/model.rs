//! The Data model page of the Settings hub: the collections and fields of the project (group `data`).

use super::NavEntry;
use crate::features::model;
use crate::i18n::key;
use crate::router::Route;

/// The Data model page, in the Data group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-model",
    label: key!("common-data-model"),
    icon: ("database", 18),
    route: || Route::Model(model::Route::Index),
    group: "data",
    order: 30,
};
