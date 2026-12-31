//! The Users entry of the sidebar: the people of the project (issue #343, a page of daily work).

use super::{NavEntry, MAIN};
use crate::features::users;
use crate::i18n::key;
use crate::router::Route;

/// The Users page, a sidebar entry for those who may manage users.
pub static ENTRY: NavEntry = NavEntry {
    testid: "nav-users",
    label: key!("common-users"),
    icon: ("user-cog", 18),
    route: || Route::Users(users::Route::List),
    group: MAIN,
    order: 10,
};
