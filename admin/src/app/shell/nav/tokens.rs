//! The API tokens page of the Settings hub (group `developer`).

use super::NavEntry;
use crate::features::auth;
use crate::i18n::key;
use crate::router::Route;

/// The API tokens page, in the Developer group of the hub.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-tokens",
    label: key!("common-api-tokens"),
    icon: ("key-round", 18),
    route: || Route::Auth(auth::Route::Tokens),
    group: "developer",
    order: 50,
};
