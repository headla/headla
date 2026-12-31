//! Roles and access (issue #106): the list of roles with their member counts (`/admin/roles`), and a page of its own for one role
//! (`/admin/roles/{role}`) with the tabs Members, Permissions (an "In plain words" box and the Access table, collections by See / Add / Edit
//! / Delete, each cell No, All or Some, with a side panel for the limits of a row; a card for each collection on a phone), Two-factor and
//! Details, and its actions (Rename, Delete) in the header.

mod access_policies;
pub(crate) mod access_table;
mod actions;
mod addresses;
mod area;
mod base;
mod cell;
mod detail;
mod details;
#[cfg(test)]
mod drive_tests;
mod fill_in;
mod fill_link;
mod fill_options;
mod head;
mod inherited_cell;
mod joined;
mod level;
mod matrix_cell;
mod members_tab;
mod new_role;
mod open_tab;
mod owner;
mod panel;
mod panel_facts;
mod person_fit;
mod plain;
mod plain_box;
mod preset;
mod refusal;
// Shared with the right panel of a role's page (`features/access/panel.rs`), which says who has a role as the list does.
pub(crate) mod role_list;
mod role_tabs;
mod rule;
mod rule_builder;
mod save;
mod scope;
mod sections;
mod source;
mod subject;
#[cfg(test)]
mod support;
mod turns;
mod words;

use crate::app::state::{AppState, Rights};
use crate::components::data_table::use_table;
use crate::components::{
    Action, Breadcrumbs, Confirm, Crumb, ErrorAlert, PageHead, ReadOnlyNotice,
};
use crate::features::access;
use crate::features::access::api as access_api;
use crate::features::users::api as users_api;
use crate::i18n::t;
use crate::router::Route;
use detail::RoleDetail;
use dioxus::prelude::*;
use headla_wire::access::{AccessPolicy, Grant, Policy, Role};
use headla_wire::users::User;
pub(crate) use level::action_label;
pub(crate) use matrix_cell::row_title;
use new_role::NewRoleModal;
use role_list::RoleTable;
use role_tabs::DetailsButtons;

/// The system resource of roles, their grants and row policies: what the page needs and what its controls ask about.
pub(crate) const ROLES: &str = "headla:roles";

/// Everything the page shows, loaded together.
#[derive(Clone, PartialEq, Default)]
pub struct RolesData {
    pub roles: Vec<Role>,
    pub grants: Vec<Grant>,
    pub policies: Vec<Policy>,
    /// The access policies (issue #1369): what a role can attach.
    pub access_policies: Vec<AccessPolicy>,
    pub users: Vec<User>,
}

impl RolesData {
    pub fn role(&self, id: &str) -> Role {
        self.roles
            .iter()
            .find(|r| r.id == id)
            .cloned()
            .unwrap_or_default()
    }
}

async fn load(st: AppState, sort: Option<String>) -> Result<RolesData, String> {
    Ok(RolesData {
        roles: access_api::sorted(st, sort).await?,
        grants: access_api::grants(st).await?,
        policies: access_api::policies(st).await?,
        access_policies: access_api::access_policies(st).await?,
        users: users_api::to_name(st).await,
    })
}

/// The list of roles, or the page of the role that is open.
#[component]
pub fn RolesPage(selected: Option<String>) -> Element {
    match selected {
        None => rsx! { RoleListPage {} },
        Some(id) => rsx! { RolePage { key: "{id}", id } },
    }
}

/// The roles as a table, with a search box and the main action "New role".
#[component]
fn RoleListPage() -> Element {
    let st = use_context::<AppState>();
    let phone = crate::app::state::prefs::window_width() <= 600;
    let columns = role_list::columns(phone);
    let list = if phone { "roles.phone" } else { "roles" };
    let table = use_table(list, &columns, 25);
    let data = use_resource(move || async move {
        let _ = (st.version)();
        load(st, table.sort_param()).await
    });
    let mut creating = use_signal(|| false);
    let search = use_signal(String::new);
    let rights = Rights::of(&st, ROLES);
    let data = match &*data.read() {
        None => None,
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok(d)) => Some(d.clone()),
    };
    rsx! {
        PageHead { icon: "shield",
            title: t!("common-roles-permissions"),
            subtitle: t!("access-roles-what-each-role-can-do"),
            // The title "Roles & permissions" needs the whole first row on a phone; the buttons are the row under it. Without New
            // (a person who may only read roles) the panel button alone stays beside the title, as on the users page (issue #546).
            stacked: rights.create,
            action: rights.create.then(|| Action::new(&t!("access-roles-new-role"), "new-role", EventHandler::new(move |_| creating.set(true))).labelled()),
        }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("access-roles-read-only"), text: t!("common-read-only-why") }
        }
        RoleTable {
            table,
            columns,
            roles: data.as_ref().map(|d| d.roles.clone()).unwrap_or_default(),
            loading: data.is_none(),
            search,
        }
        if creating() {
            NewRoleModal { open: creating }
        }
    }
}

/// One role on a page of its own: the way back, its name and actions (Cancel and Save on the Details tab), then the tabs.
#[component]
fn RolePage(id: String) -> Element {
    let st = use_context::<AppState>();
    let addresses = use_signal(|| None::<addresses::Addresses>);
    let data = use_resource(move || async move {
        let version = (st.version)();
        let data = load(st, None).await;
        addresses::reloaded(addresses, version);
        data
    });
    let tab = use_signal(|| open_tab::take("permissions"));
    use_context_provider(|| open_tab::TabHandle(tab));
    let details = use_signal(|| None::<details::Details>);
    let mut confirm = use_signal(|| false);
    let data = match &*data.read() {
        None => return rsx! { PageHead { icon: "shield", title: t!("common-roles-permissions") } },
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok(d)) => d.clone(),
    };
    let Some(role) = data.roles.iter().find(|r| r.id == id).cloned() else {
        return rsx! {
            PageHead { icon: "shield", title: t!("common-roles-permissions") }
            div { class: "empty", "data-testid": "role-missing", {t!("access-roles-not-found")} }
        };
    };
    let delete_id = id.clone();
    let rights = Rights::of(&st, ROLES);
    // Rename and Delete role are in the menu of the header (the delete is not the most prominent thing on the page); the built-in
    // roles and the Administrator role can't be deleted (issue #508).
    let menu = head::menu(rights, role.built_in || role.is_superuser, tab, confirm);
    rsx! {
        Breadcrumbs { crumbs: vec![Crumb::to(&t!("common-roles-permissions"), Route::Access(access::Route::Roles(None))), Crumb::here(&role.name)] }
        // The bar of a form page, as on the page of a person: it stays at the top, and holds Cancel and Save on the Details tab.
        PageHead { icon: "shield", title: role.name.clone(), subtitle: role.description.clone(), more: menu, bar: t!("access-roles-actions"),
            if tab() == "details" && rights.change && (!role.built_in || details::panel_switch_editable(&role, false)) {
                DetailsButtons { role: role.clone(), draft: details }
            }
        }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("access-roles-read-only"), text: t!("common-read-only-why") }
        }
        RoleDetail { data, current: id, tab, rights, details, addresses }
        if confirm() {
            Confirm {
                title: t!("access-roles-delete-role-2"), text: t!("access-roles-its-grants-and-row-policies"), confirm_label: t!("access-roles-delete-role"),
                on_confirm: move |_| actions::delete_role(st, delete_id.clone(), confirm), on_close: move |_| confirm.set(false),
            }
        }
    }
}
