//! The Activity entry of the sidebar: the log of changes and security events (issue #343, a page of daily work).

use super::{NavEntry, MAIN};
use crate::features::activity;
use crate::i18n::key;
use crate::router::Route;

/// The Activity page, a sidebar entry for those who may read the activity.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-activity",
    label: key!("common-activity"),
    icon: ("clock", 18),
    route: || Route::Activity(activity::Route::Log),
    group: MAIN,
    order: 20,
};
