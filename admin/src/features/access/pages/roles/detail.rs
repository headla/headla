//! The role that is open (issue #106): the tabs Members, Permissions, Two-factor and Details (its name and actions are in the header of the page).

use super::access_table::AccessTable;
use super::addresses::AddressesDraft;
use super::members_tab::MembersTab;
use super::plain_box::PlainBox;
use super::role_tabs::{DetailsDraft, DetailsTab, TwoFactorTab};
use super::subject::subject;
use super::RolesData;
use crate::app::state::Rights;
use crate::components::Tabs;
use crate::i18n::t;
use dioxus::prelude::*;

/// (key, label) of the role's tabs.
fn tabs() -> Vec<(String, String)> {
    [
        ("members", t!("common-members")),
        ("permissions", t!("access-tab-permissions")),
        ("two-factor", t!("access-tab-two-factor")),
        ("details", t!("access-tab-details")),
    ]
    .into_iter()
    .map(|(k, l)| (k.to_string(), l))
    .collect()
}

#[component]
pub fn RoleDetail(
    data: RolesData,
    current: String,
    tab: Signal<String>,
    rights: Rights,
    details: DetailsDraft,
    addresses: AddressesDraft,
) -> Element {
    let role = data.role(&current);
    let (built_in, superuser) = (role.built_in, role.is_superuser);
    // A person who may only read roles still switches every tab and reads it; nothing in it can be changed (issue #546).
    let locked = !rights.change;
    rsx! {
        div { class: "role-page", "data-testid": "role-page",
            Tabs { tabs: tabs(), active: tab }
            div { class: "card flush role-body",
                if tab() == "members" {
                    MembersTab { users: data.users.clone(), current: current.clone(), holders: role.users.clone(), built_in }
                } else if tab() == "two-factor" {
                    TwoFactorTab { role: role.clone(), locked, addresses }
                } else if tab() == "details" {
                    DetailsTab { key: "{current}", role: role.clone(), roles: data.roles.clone(), access_policies: data.access_policies.clone(), draft: details, locked, deletes: rights.delete }
                } else {
                    PlainBox { role: role.clone(), roles: data.roles.clone(), grants: data.grants.clone(), policies: data.policies.clone(), access_policies: data.access_policies.clone() }
                    if superuser {
                        div { class: "empty", {t!("access-roles-superusers-bypass-grants-and-row")} }
                    } else {
                        AccessTable { roles: data.roles.clone(), grants: data.grants.clone(), policies: data.policies.clone(), access_policies: data.access_policies.clone(), current: current.clone(), who: subject(&current, &role.name), locked }
                    }
                }
            }
        }
    }
}
