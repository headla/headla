//! The Webhooks page of the Settings hub (group `developer`).

use super::NavEntry;
use crate::features::automations;
use crate::i18n::key;
use crate::router::Route;

/// The Webhooks page, in the Developer group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-webhooks",
    label: key!("automations-routes-webhooks"),
    icon: ("webhook", 18),
    route: || Route::Automations(automations::Route::Webhooks),
    group: "developer",
    order: 60,
};
