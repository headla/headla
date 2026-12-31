//! The Server status page of the Settings hub (group `system`). It watches the server and sets nothing up (issue #342), so it
//! needs what Project settings needs: who may change the settings may see it.

use super::NavEntry;
use crate::features::settings;
use crate::i18n::key;
use crate::router::Route;

/// The Server status page, in the System group of the hub, beside Background jobs.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-server",
    label: key!("settings-server-title"),
    icon: ("server", 18),
    route: || Route::Settings(settings::Route::Server),
    group: "system",
    order: 100,
};
