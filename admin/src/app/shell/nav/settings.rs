//! The Project settings page of the Settings hub (group `project`).

use super::NavEntry;
use crate::features::settings;
use crate::i18n::key;
use crate::router::Route;

/// The Project settings page, in the Project group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-settings",
    label: key!("settings-hub-project-settings"),
    icon: ("sliders-horizontal", 18),
    route: || Route::Settings(settings::Route::Page),
    group: "project",
    order: 80,
};
