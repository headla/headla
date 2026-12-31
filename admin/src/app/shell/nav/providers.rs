//! The Sign-in providers page of the Settings hub (group `project`).

use super::NavEntry;
use crate::features::auth;
use crate::i18n::key;
use crate::router::Route;

/// The Sign-in providers page, in the Project group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-providers",
    label: key!("auth-providers-title"),
    icon: ("log-in", 18),
    route: || Route::Auth(auth::Route::Providers),
    group: "project",
    order: 90,
};
