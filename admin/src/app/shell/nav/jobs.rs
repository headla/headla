//! The Background jobs page of the Settings hub (group `system`).

use super::NavEntry;
use crate::features::jobs;
use crate::i18n::key;
use crate::router::Route;

/// The Background jobs page, in the System group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-jobs",
    label: key!("common-jobs"),
    icon: ("zap", 18),
    route: || Route::Jobs(jobs::Route::Queue),
    group: "system",
    order: 70,
};
