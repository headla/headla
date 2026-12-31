//! The Roles and permissions page of the Settings hub (group `data`).

use super::NavEntry;
use crate::features::access;
use crate::i18n::key;
use crate::router::Route;

/// The Roles & permissions page, in the Data and access group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-roles",
    label: key!("common-roles-permissions"),
    icon: ("shield", 18),
    route: || Route::Access(access::Route::Roles(None)),
    group: "data",
    order: 40,
};
