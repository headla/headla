//! The right panel of a role's page (`role`): the members, the kind, the two-factor rule and when the role was made and changed.

use super::PanelView;
use crate::features::access::{self, RolePanel};
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::Entry;

/// The panel of a role's page.
pub struct Role;

/// The view of the role panel (`role`).
pub static ENTRY: Role = Role;

impl Entry for Role {
    fn id(&self) -> &'static str {
        "role"
    }
}

impl PanelView for Role {
    fn render(&self, route: Route) -> Element {
        match route {
            Route::Access(access::Route::Roles(Some(id))) => rsx! { RolePanel { key: "{id}", id } },
            _ => rsx! {},
        }
    }
}
