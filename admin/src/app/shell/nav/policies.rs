//! The Policies page of the Settings hub (group `data`), next to Roles & permissions.

use super::NavEntry;
use crate::features::access;
use crate::i18n::key;
use crate::router::Route;

/// The Policies page, in the Data and access group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-policies",
    label: key!("access-policies-title"),
    icon: ("clipboard-check", 18),
    route: || Route::Access(access::Route::Policies(None)),
    group: "data",
    order: 41,
};
